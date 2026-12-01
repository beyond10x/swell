//! Fault injection (`docs/design/host-interface.md`, decision 10, HOST-71 and HOST-157): a
//! broken engine invariant found inside `parse_script`, `parse_module`, `link`, `create_realm`
//! or `collect` makes that call answer `Terminated(EngineFault)`, `state()` then reads
//! `Faulted`, and every other entry point and read answers `Err(HostError::Faulted)` without
//! calling a hook (HOST-48).
//!
//! No input of the interface reaches a broken invariant on purpose, so the test build has a
//! switch: with the feature `fault-injection` of `crates/swell/Cargo.toml` (off by default),
//! `Agent::inject_fault` makes the next call of one of the five find one. The test is listed
//! in every build and runs with the feature, as a module of the one test binary:
//! `cargo nextest run -p swell --features fault-injection --test main -E 'test(/^faults::/)'`.
//! Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

#[cfg(feature = "fault-injection")]
use crate::support;

#[cfg(feature = "fault-injection")]
mod injected {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::support::host::{TestHost, agent, realm};
    use super::support::script::parse;
    use swell::{
        Agent, AgentState, FaultPoint, HostError, Module, ModuleStatus, Outcome, Parsed, Realm,
        Source, Termination,
    };

    /// Every entry point and read of slice 1 but `state()`, on a faulted agent: each answers
    /// `Err(HostError::Faulted)`, a `with_cx` closure and a setup closure do not run, and
    /// `credit_host_bytes` of `charge`, made before the fault, answers `Err(HostError::Faulted)`
    /// while the handle, dropped in the call, gives its bytes to its own queue without a panic;
    /// `error_summary` of `root`, taken before the fault, answers `Err(HostError::Faulted)`.
    fn answers_faulted_everywhere(
        agent: &mut Agent<TestHost>,
        realm: &Realm,
        charge: swell::HostBytes,
        root: swell::Root,
    ) {
        let ran = Rc::new(Cell::new(false));
        assert_eq!(agent.state(), AgentState::Faulted);
        assert!(matches!(
            agent.credit_host_bytes(charge),
            Err(HostError::Faulted)
        ));
        assert!(matches!(
            agent.error_summary(&root),
            Err(HostError::Faulted)
        ));
        assert!(matches!(agent.collect(), Err(HostError::Faulted)));
        assert!(matches!(agent.heap_bytes(), Err(HostError::Faulted)));
        assert!(matches!(agent.live_bytes(), Err(HostError::Faulted)));
        assert!(matches!(agent.last_entry_steps(), Err(HostError::Faulted)));
        assert!(matches!(
            agent.parse_script(realm, Source::Utf8("1;"), None),
            Err(HostError::Faulted)
        ));
        let flag = Rc::clone(&ran);
        let mut setup = move |_cx: &mut swell::HookCx<'_, TestHost>, _realm: swell::RealmRef| {
            flag.set(true);
            Err(swell::Abrupt::Throw(swell::Value::Undefined))
        };
        assert!(matches!(
            agent.create_realm(Some(&mut setup), None),
            Err(HostError::Faulted)
        ));
        assert!(matches!(
            agent.global_object(realm),
            Err(HostError::Faulted)
        ));
        assert!(matches!(
            agent.realm_host_defined(realm),
            Err(HostError::Faulted)
        ));
        let flag = Rc::clone(&ran);
        assert!(matches!(
            agent.with_cx(realm, move |_cx| flag.set(true)),
            Err(HostError::Faulted)
        ));
        assert!(!ran.get(), "no closure of the host ran");
        assert!(
            agent.host().calls.is_empty(),
            "no hook was called: {:?}",
            agent.host().calls
        );
    }

    /// HOST-71: with the switch at each of `parse_script`, `parse_module`, `link`,
    /// `create_realm` and `collect`, the call answers `Terminated(EngineFault)`, `state()` reads
    /// `Faulted`, and the agent answers every other call with `Err(HostError::Faulted)`
    /// (HOST-48). The switch fires once and at
    /// its call only: the calls before it answer as they would without it.
    pub(super) fn host_71_injected_fault_at_each_call_faults_the_agent() {
        for point in [
            FaultPoint::ParseScript,
            FaultPoint::ParseModule,
            FaultPoint::Link,
            FaultPoint::CreateRealm,
            FaultPoint::Collect,
        ] {
            let mut agent = agent().unwrap();
            let realm = realm(&mut agent);
            let charge = agent
                .with_cx(&realm, |cx| cx.charge_host_bytes(8))
                .unwrap()
                .unwrap();
            let script = parse(&mut agent, &realm, "var kept = 1;");
            let root = agent.global_object(&realm).unwrap();
            agent.inject_fault(point);
            // The calls that are not the switch's are not touched by it.
            if point != FaultPoint::ParseScript {
                let _ = parse(&mut agent, &realm, "2;");
            }
            if point != FaultPoint::ParseModule {
                let parsed = agent.parse_module(&realm, Source::Utf8("export let y = 2;"), None);
                assert!(matches!(parsed, Ok(Parsed::Parsed(_))), "{parsed:?}");
            }
            if point != FaultPoint::Link && point != FaultPoint::ParseModule {
                let module = loaded_module(&mut agent, &realm);
                assert!(matches!(agent.link(&module), Ok(Outcome::Normal(()))));
            }
            if point != FaultPoint::CreateRealm {
                let _second = realm_or_panic(&mut agent);
            }
            if point != FaultPoint::Collect {
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            }
            assert!(matches!(
                agent.evaluate_script(&script),
                Ok(Outcome::Normal(_))
            ));
            assert_eq!(agent.state(), AgentState::Alive, "{point:?}");

            let faulted = match point {
                FaultPoint::ParseScript => matches!(
                    agent.parse_script(&realm, Source::Utf8("var x = 1;"), None),
                    Ok(Parsed::Terminated(Termination::EngineFault))
                ),
                FaultPoint::ParseModule => matches!(
                    agent.parse_module(&realm, Source::Utf8("export let x = 1;"), None),
                    Ok(Parsed::Terminated(Termination::EngineFault))
                ),
                FaultPoint::Link => {
                    let module = loaded_module(&mut agent, &realm);
                    matches!(
                        agent.link(&module),
                        Ok(Outcome::Terminated(Termination::EngineFault))
                    )
                }
                FaultPoint::CreateRealm => matches!(
                    agent.create_realm(None, None),
                    Ok(Outcome::Terminated(Termination::EngineFault))
                ),
                FaultPoint::Collect => matches!(
                    agent.collect(),
                    Ok(Outcome::Terminated(Termination::EngineFault))
                ),
            };
            assert!(faulted, "{point:?} did not answer Terminated(EngineFault)");
            answers_faulted_everywhere(&mut agent, &realm, charge, root);
            assert!(matches!(
                agent.evaluate_script(&script),
                Err(HostError::Faulted)
            ));
            assert!(matches!(
                agent.script_host_defined(&script),
                Err(HostError::Faulted)
            ));
        }
    }

    /// HOST-71 for `parse_module` (`FaultPoint::ParseModule`): a broken invariant found inside
    /// `parse_module` makes it answer `Terminated(EngineFault)` and `state()` read `Faulted`;
    /// the module parsed before then answers `Err(HostError::Faulted)` to every call that takes
    /// it, and so does every other entry point (HOST-48).
    pub(super) fn a_fault_in_parse_module_faults_the_agent() {
        let mut agent = agent().unwrap();
        let realm = realm(&mut agent);
        let charge = agent
            .with_cx(&realm, |cx| cx.charge_host_bytes(8))
            .unwrap()
            .unwrap();
        let root = agent.global_object(&realm).unwrap();
        let Ok(Parsed::Parsed(module)) =
            agent.parse_module(&realm, Source::Utf8("import './a.js';"), None)
        else {
            panic!("the module did not parse");
        };
        agent.inject_fault(FaultPoint::ParseModule);
        assert!(matches!(
            agent.parse_module(&realm, Source::Utf8("export default 1;"), None),
            Ok(Parsed::Terminated(Termination::EngineFault))
        ));
        answers_faulted_everywhere(&mut agent, &realm, charge, root);
        assert!(matches!(
            agent.parse_module(&realm, Source::Utf8("1;"), None),
            Err(HostError::Faulted)
        ));
        assert!(matches!(
            agent.load_requested_modules(&module, None),
            Err(HostError::Faulted)
        ));
        assert_eq!(agent.module_status(&module), Err(HostError::Faulted));
        assert!(matches!(
            agent.module_host_defined(&module),
            Err(HostError::Faulted)
        ));
        assert_eq!(agent.requested_modules(&module), Err(HostError::Faulted));
        assert!(agent.host().loads.is_empty(), "no hook was called");
    }

    /// A second realm, which must be made.
    fn realm_or_panic(agent: &mut Agent<TestHost>) -> Realm {
        realm(agent)
    }

    /// A module of no request, parsed and loaded: `Unlinked`.
    fn loaded_module(agent: &mut Agent<TestHost>, realm: &Realm) -> Module {
        let Ok(Parsed::Parsed(module)) =
            agent.parse_module(realm, Source::Utf8("export let x = 1;"), None)
        else {
            panic!("the module did not parse");
        };
        assert!(matches!(
            agent.load_requested_modules(&module, None),
            Ok(Outcome::Normal(_))
        ));
        assert_eq!(agent.module_status(&module), Ok(ModuleStatus::Unlinked));
        module
    }

    /// HOST-157: a broken engine invariant found inside `parse_module` or `link` makes that
    /// call answer `Terminated(EngineFault)` and `state()` then read `Faulted`; the module the
    /// call was given, and every other one, then answers `Err(HostError::Faulted)` to `link`,
    /// `evaluate_module` and `module_status`, and no hook is called.
    pub(super) fn host_157_injected_fault_in_parse_module_or_link_faults_the_agent() {
        for point in [FaultPoint::ParseModule, FaultPoint::Link] {
            let mut agent = agent().unwrap();
            let realm = realm(&mut agent);
            let module = loaded_module(&mut agent, &realm);
            agent.inject_fault(point);
            let faulted = match point {
                FaultPoint::ParseModule => matches!(
                    agent.parse_module(&realm, Source::Utf8("export default 1;"), None),
                    Ok(Parsed::Terminated(Termination::EngineFault))
                ),
                _ => matches!(
                    agent.link(&module),
                    Ok(Outcome::Terminated(Termination::EngineFault))
                ),
            };
            assert!(faulted, "{point:?} did not answer Terminated(EngineFault)");
            assert_eq!(agent.state(), AgentState::Faulted, "{point:?}");
            assert!(matches!(agent.link(&module), Err(HostError::Faulted)));
            assert!(matches!(
                agent.evaluate_module(&module),
                Err(HostError::Faulted)
            ));
            assert_eq!(agent.module_status(&module), Err(HostError::Faulted));
            assert!(agent.host().calls.is_empty(), "{:?}", agent.host().calls);
        }
    }
}

/// HOST-157, listed in every build and run with the feature `fault-injection`.
#[test]
#[cfg_attr(
    not(feature = "fault-injection"),
    ignore = "needs the feature fault-injection: cargo nextest run -p swell --features fault-injection --test main -E 'test(/^faults::/)'"
)]
fn host_157_injected_fault_in_parse_module_or_link_faults_the_agent() {
    #[cfg(feature = "fault-injection")]
    injected::host_157_injected_fault_in_parse_module_or_link_faults_the_agent();
}

/// HOST-71, listed in every build. Without the feature `fault-injection` the switch does not
/// exist and the test is ignored; the gate's run with the feature runs it.
#[test]
#[cfg_attr(
    not(feature = "fault-injection"),
    ignore = "needs the feature fault-injection: cargo nextest run -p swell --features fault-injection --test main -E 'test(/^faults::/)'"
)]
fn host_71_injected_fault_at_each_call_faults_the_agent() {
    #[cfg(feature = "fault-injection")]
    injected::host_71_injected_fault_at_each_call_faults_the_agent();
}

/// HOST-71 for `parse_module`, listed in every build and run with the feature `fault-injection`.
#[test]
#[cfg_attr(
    not(feature = "fault-injection"),
    ignore = "needs the feature fault-injection: cargo nextest run -p swell --features fault-injection --test main -E 'test(/^faults::/)'"
)]
fn a_fault_in_parse_module_faults_the_agent() {
    #[cfg(feature = "fault-injection")]
    injected::a_fault_in_parse_module_faults_the_agent();
}

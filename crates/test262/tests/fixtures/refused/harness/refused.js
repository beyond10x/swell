// Written for the tests of swell-test262: a harness file the parser refuses (a function
// declaration as an if clause of Annex B comes with slice 18).

var identity = 1; if (identity) function f() {}

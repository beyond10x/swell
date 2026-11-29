import { cycle } from "../cycle.mjs";
export const value = { name: "value" };
export function describe() {
  return "value sees " + cycle();
}
print("lib/value.mjs");

import { describe } from "./lib/value.mjs";
import "./main.mjs";
export function cycle() {
  return "cycle";
}
print("cycle.mjs", typeof describe);

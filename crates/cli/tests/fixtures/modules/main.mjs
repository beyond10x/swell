import { value, describe } from "./lib/value.mjs";
import { value as same } from "./lib/../lib/value.mjs";
print("main", value.name, value === same, describe());

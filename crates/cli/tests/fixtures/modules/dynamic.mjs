import("./lib/value.mjs").then(
  () => print("loaded"),
  () => print("rejected"),
);
print("after import");

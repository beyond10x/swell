// sec-let-and-const-declarations: held "await using declaration"
async function f() {
  await using a = null, b = null;
}

// sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset: an await using head makes each pass of a for-of and of a for-await-of a scope of resources that is disposed by a loop of awaits
async function f(list, g) {
  for (await using x of list) {
    g(x);
  }
  for await (await using y of list) {
    g(y);
  }
}

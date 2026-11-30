// sec-for-in-and-for-of-statements-runtime-semantics-labelledevaluation: a using declaration in a for-of head disposes at the end of each pass, one in a for head when the loop ends
function f(list, use) {
  for (using x of list) {
    use(x);
  }
  for (using y = list; use(y); ) {
    use(y);
  }
}

var log = [];
a: { try { try { break a; } finally { log.push(1); } } finally { log.push(2); } log.push(3); }
log.push(4);
b: { try { break b; } finally { log.push(5); } }
c: { d: { try { break c; } finally { break d; } } log.push(6); }
log.length;

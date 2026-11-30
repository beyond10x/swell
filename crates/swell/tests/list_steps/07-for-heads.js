var fs = [];
for (let i = 0; i < 2; i++) { fs.push(() => i); }
for (const k in { a: 1, b: 2 }) { fs.push(() => k); }
for (let [p, q] of [[1, 2]]) { fs.push(() => p + q); }
for (var v of [1]) ;
fs[0]() + fs[1]() + fs[2]() + fs[3]() + fs[4]();

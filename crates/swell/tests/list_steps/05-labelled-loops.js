var n = 0;
a: for (;;) { b: for (;;) { n++; if (n > 2) break a; continue a; } }
c: while (n < 5) { n++; continue c; }
d: do { n++; if (n < 8) continue d; } while (n < 8);
n;

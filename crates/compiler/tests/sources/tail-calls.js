// sec-tail-position-calls: a call in tail position of a strict function is a tail call, and the same call in a try block, a for-of body or sloppy code is a plain call
function g(n) { return n; }
function direct(n) { 'use strict'; return g(n); }
function branches(c, n) { 'use strict'; return c ? g(n) : c && g(n + 1); }
function sequence(n) { 'use strict'; return (n, g(n)); }
function optional(o, n) { 'use strict'; return o?.g(n); }
function spread(a) { 'use strict'; return g(...a); }
function evaluated(n) { 'use strict'; return eval(n); }
function guarded(n) { 'use strict'; try { return g(n); } catch (e) { return g(e); } }
function looped(a) { 'use strict'; for (var x of a) { return g(x); } }
function sloppy(n) { return g(n); }

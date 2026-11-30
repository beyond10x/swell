var r;
try { let a = 1; r = a; } catch (e) { let b = 2; } finally { let c = 3; r += c; }
try { throw 1; } catch ({ message }) { let d = 4; } finally { ; }
r;

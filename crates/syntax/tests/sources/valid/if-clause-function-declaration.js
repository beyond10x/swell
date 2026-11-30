// sec-functiondeclarations-in-ifstatement-statement-clauses: parses
// sloppy-only
if (a) function f() {}
if (a) function g() {} else function h() {}
if (a) ; else function k() {}
L: function m() {}
L: M: function n() {}
{ L: function p() {} }

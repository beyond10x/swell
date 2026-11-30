class C { static { var q = 1; ; { let z = q; } } m() { ; ; return 2; } static s = 3; #p = 4; get p() { return this.#p; } }
class D extends C { constructor() { super(); ; } }
new D().p;

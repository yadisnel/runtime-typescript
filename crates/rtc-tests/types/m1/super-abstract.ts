// A subclass cannot reach through super what its base leaves abstract.
abstract class Base { abstract run(): number; walk(): number { return this.run(); } }
class Child extends Base { run(): number { return super.run() + super.walk(); } }
class Last extends Child { override run(): number { return super.run(); } }
export { Last };

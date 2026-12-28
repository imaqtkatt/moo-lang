class Main

let class Main foo: int => int
def class Main foo: x => x

let class Main toss-err: str => int ! str
def class Main toss-err: msg =>
  Ret = 42;
  A = ?err msg;
  Ret

let class Main main => int ! str
def class Main main =>
  X = ?Main toss-err: 'bruh';
  Main foo: X

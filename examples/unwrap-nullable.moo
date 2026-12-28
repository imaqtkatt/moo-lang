class Main

let class Main get-val => ?int
def class Main get-val => null

let class Main main => ?int
def class Main main =>
  X = ?Main get-val;
  Y = 42;
  Z = 43;
  99

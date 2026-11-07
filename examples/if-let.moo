-- LuckyNumber

class LuckyNumber n: ?int

let LuckyNumber get-or: int => int
def LuckyNumber get-or: x =>
  if let @n as n
    then n
    else x

-- Main

class Main

let class Main main => int
def class Main main =>
  lucky = new LuckyNumber n: null;
  lucky get-or: 42

-- Node

class Node[T] value: T next: ?Node[T]

let Node next => ?Node[T]
def Node next => @next

-- LinkedList

class LinkedList[T] head: ?Node[T]

let class LinkedList singleton: ?Node[T] => LinkedList[T]
def class LinkedList singleton: node => new LinkedList[T] head: node

let LinkedList empty? => bool
def LinkedList empty? => if let @head then false else true

let LinkedList set-head: ?Node[T]
def LinkedList set-head: node => @head = node

let class LinkedList empty => LinkedList[T]
def class LinkedList empty => new LinkedList[T] head: null

let LinkedList add: T => LinkedList[T]
def LinkedList add: x =>
  new-head = new Node[T] value: x next: @head;
  new LinkedList[T] head: new-head

let LinkedList pop => LinkedList[T]
def LinkedList pop =>
  if let @head as head
    then LinkedList singleton: head next
    else self

let LinkedList add-mut: T
def LinkedList add-mut: x =>
  new-head = new Node[T] value: x next: @head;
  self set-head: new-head

-- Main

class Main

let class Main main => LinkedList[int]
def class Main main =>
  -- let list = LinkedList[_] empty in
  list = new LinkedList[int] head: null;
  list add: 1
     & add: 2
     & add: 3

-- or with cascade syntax
-- list add-mut: 1,
--      add-mut: 2,
--      add-mut: 3;
-- list

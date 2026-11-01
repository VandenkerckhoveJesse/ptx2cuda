use std::collections::HashMap;

// Types
type Nat = usize;

pub type Label = String;

// Shared
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Type {B32, U32, S32, Pred}

#[derive(Debug, PartialEq)]
pub enum Mode {Lo, Wide, Hi}

// Kernel In Vec<Block> blocks are represented in order, first is entry. HashMap<Label, usize> links label to index of block.
pub struct Kernel(pub String, pub Vec<Block>, pub HashMap<Label, usize>);

pub struct Block (pub Vec<Statement>);

#[derive(Debug, PartialEq)]
pub enum Statement {
    InstructionStatement(Option<Guard>, Instruction),
    DirectiveStatement(Directive)
}

#[derive(Debug, PartialEq)]
pub enum Directive {
    Reg(Type, String)
}

// Predicate
#[derive(Debug, PartialEq)]
pub struct Guard(pub bool, pub Register);

// Instruction
#[derive(Debug, PartialEq)]
pub enum Instruction {
    Add(Type, Register, Operand, Operand),
    Sub(Type, Register, Operand, Operand),
    Mul(Mode, Type, Register, Operand, Operand),
    Bra(Label),
    Mov(Type, Register, Operand),
    Setp(Comparison, Type, Register, Operand, Operand),
    St(StateSpace, Type, Address, Operand),
    Ret,
}

#[derive(Debug, PartialEq)]
pub enum Comparison {
    Ne
}

#[derive(Debug, PartialEq)]
pub enum StateSpace {
    Global
}

// Operand
#[derive(Debug, PartialEq)]
pub enum Operand {
    Register(Register),
    Immediate(Immediate)
    // review: should label also be part of operand, according to PTX spec its part of it, but only limited instructions use it
}

#[derive(Debug, PartialEq)]
pub enum Immediate {
    Int(i64)
}

#[derive(Debug, PartialEq)]
pub struct Address(pub String);

// Register
#[derive(Debug, PartialEq)]
pub enum Register { // todo review this, because things like add apparently cannot have special register, so only some ...
    Named(String),
    Special(SpecialReg),  // %tid.x -> Special(Tid, X)
}
#[derive(Debug, PartialEq)]
pub enum SpecialReg {
    Ctaid(Dim),
    Tid(Dim)
}
#[derive(Debug, PartialEq)]
pub enum Dim { X, Y, Z }
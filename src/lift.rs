// Part of front end of decompiler, lifts parsed AST code into the intermediary representation.

use crate::ir::{
    Address, Block, Comparison, Dim, Directive, Guard, Immediate, Instruction, Kernel, Label, Mode,
    Operand, Register, SpecialReg, StateSpace, Statement, Type,
};
use ptx_syntax::r#type::instruction::Inst;
use ptx_syntax::r#type::instruction::add::AddType;
use ptx_syntax::r#type::instruction::add::section_0::Type as AddiType;
use ptx_syntax::r#type::instruction::bra::BraUni;
use ptx_syntax::r#type::instruction::mov::MovType;
use ptx_syntax::r#type::instruction::mov::section_0::Type as PtxType;
use ptx_syntax::r#type::instruction::mul::section_0::{Mode as PtxMode, Type as MultType};
use ptx_syntax::r#type::instruction::setp::SetpCmpopFtzType;
use ptx_syntax::r#type::instruction::setp::section_0::Cmpop as PtxCmpop;
use ptx_syntax::r#type::instruction::st::section_0::{Ss, Type as StType};
use ptx_syntax::r#type::instruction::sub::section_0::Type as SubtType;
use ptx_syntax::r#type::{AddressBase, AddressOperand, DataType, FunctionStatement, GeneralOperand, Immediate as PtxImmediate, Instruction as PtxInstruction, Module, ModuleDirective, Operand as PtxOperand, Predicate as PtxPredicate, RegisterDirective, RegisterTarget, StatementDirective};
use std::collections::HashMap;
use std::iter::Peekable;
use std::os::macos::raw::stat;
use std::vec::IntoIter;

pub fn lift(ast: Module) -> Result<Kernel, String> {
    let entry = ast
        .directives
        .into_iter()
        .find_map(|d| match d {
            ModuleDirective::EntryFunction { directive, .. } => Some(directive),
            _ => None,
        })
        .ok_or("unsupported PTX module: no entry function")?;

    let body = entry
        .body
        .ok_or_else(|| "unsupported entry function: it has no body")?;

    let mut labels: HashMap<Label, usize> = HashMap::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut iterator = body.statements.into_iter().peekable();
    while let Some((block, label)) = lift_block(&mut iterator)? {
        if let Some(label) = label {
            labels.insert(label, blocks.len());
        }
        blocks.push(block)
    }
    Ok(Kernel(entry.name.val, blocks, labels)) // todo do something usefull
}

fn lift_block(
    iter: &mut Peekable<IntoIter<FunctionStatement>>,
) -> Result<Option<(Block, Option<Label>)>, String> {
    if iter.peek().is_none() {
        return Ok(None);
    }

    let mut lbl: Option<Label> = None;
    let mut statements: Vec<Statement> = Vec::new();
    while let Some(item) = iter.next() {
        match item {
            FunctionStatement::Label { label, .. } => lbl = Some(label.val),
            statement => {
                statements.extend(lift_statement(statement)?)
            }
        }
        if matches!(iter.peek(), Some(FunctionStatement::Label { .. })) {
            // if next is label we are end of block
            break;
        }
    }
    Ok(Some((Block(statements), lbl)))
}

fn lift_statement(statement: FunctionStatement) -> Result<Vec<Statement>, String> {
    match statement {
        FunctionStatement::Instruction {
            instruction: PtxInstruction {
                predicate, inst, ..
            },
            ..
        } => {
            return Ok(vec![Statement::InstructionStatement(
                lift_guard(predicate)?,
                lift_instruction(inst)?,
            )]);
        }
        FunctionStatement::Directive {
            directive: _directive,
            ..
        } => {
            let directives = lift_directive(_directive)?;
            Ok(directives
                .into_iter()
                .map(Statement::DirectiveStatement)
                .collect())
        } ,
        unsupported => {
            return Err(format!(
                "unsupported PTX function statement: {unsupported:?}"
            ));
        }
    }
}

fn lift_directive(directive: StatementDirective) -> Result<Vec<Directive>, String> {
    match directive {
        StatementDirective::Reg {
            directive, ..
        } => lift_register_directive(directive),
        unsupported => Err(format!("unsupported PTX directive: {unsupported:?}")),
    }
}

fn lift_register_directive(directive: RegisterDirective) -> Result<Vec<Directive>, String> {
    let mut res = Vec::new();
    let typ = lift_type(directive.ty)?;
    for RegisterTarget{name, range, ..} in directive.registers {
        if let Some(range) = range {
            for i in 0..range {
                res.push(Directive::Reg(typ, format!("{}{}", name.val, i) ))
            }
        } else {
            res.push(Directive::Reg(typ, name.val))
        }
    }
    Ok(res)
}

fn lift_guard(predicate: Option<PtxPredicate>) -> Result<Option<Guard>, String> {
    let Some(PtxPredicate {
        negated,
        operand: PtxOperand::Register {
            operand: register, ..
        },
        ..
    }) = predicate
    else {
        return Ok(None);
    };
    Ok(Some(Guard(negated, Register::Named(register.name))))
}

fn lift_instruction(inst: Inst) -> Result<Instruction, String> {
    match inst {
        Inst::BraUni(BraUni { uni, tgt, .. }) => Ok(Instruction::Bra(lift_label(tgt)?)),
        Inst::RetUni(_) => Ok(Instruction::Ret),
        Inst::MovType(MovType { type_, d, a, .. }) => {
            let Operand::Register(destination) = lift_operand(d)? else {
                return Err("mov destination must be a register".into());
            };
            Ok(Instruction::Mov(
                lift_type(type_)?,
                destination,
                lift_operand(a)?,
            ))
        }
        Inst::SetpCmpopFtzType(SetpCmpopFtzType {
            cmpop,
            ftz,
            type_,
            p,
            q,
            a,
            b,
            span,
        }) => {
            let Operand::Register(destination) = lift_operand(p)? else {
                return Err("mov destination must be a register".into());
            };
            Ok(Instruction::Setp(
                lift_comparison(cmpop)?,
                lift_type(type_)?,
                destination,
                lift_operand(a)?,
                lift_operand(b)?,
            ))
        }
        Inst::StWeakSsCopLevelCacheHintVecType(StWeakSsCopLevelCacheHintVecType {
            weak,
            ss,
            cop,
            level_cache_hint,
            vec,
            type_,
            a,
            b,
            ..
        }) => Ok(Instruction::St(
            lift_statespace(ss)?,
            lift_type(type_)?,
            lift_address(a)?,
            lift_operand(b)?,
        )),
        Inst::AddType(AddType { type_, d, a, b, .. }) => {
            let Operand::Register(destination) = lift_operand(d)? else {
                return Err("add destination must be a register".into());
            };
            Ok(Instruction::Add(
                lift_type(type_)?,
                destination,
                lift_operand(a)?,
                lift_operand(b)?,
            ))
        }
        Inst::SubType(SubType { type_, d, a, b, .. }) => {
            let Operand::Register(destination) = lift_operand(d)? else {
                return Err("sub destination must be a register".into());
            };
            Ok(Instruction::Sub(
                lift_type(type_)?,
                destination,
                lift_operand(a)?,
                lift_operand(b)?,
            ))
        }
        Inst::MulModeType(MulModeType {
            mode,
            type_,
            d,
            a,
            b,
            ..
        }) => {
            let Operand::Register(destination) = lift_operand(d)? else {
                return Err("mul destination must be a register".into());
            };
            Ok(Instruction::Mul(
                lift_mode(mode)?,
                lift_type(type_)?,
                destination,
                lift_operand(a)?,
                lift_operand(b)?,
            ))
        }

        unsupported => Err(format!("unsupported PTX instruction: {unsupported:?}")),
    }
}

fn lift_mode(mode: PtxMode) -> Result<Mode, String> {
    match mode {
        PtxMode::Lo => Ok(Mode::Lo),
        PtxMode::Hi => Ok(Mode::Hi),
        PtxMode::Wide => Ok(Mode::Wide),
    }
}

fn lift_statespace(ss: Option<Ss>) -> Result<StateSpace, String> {
    let Some(Ss::Global) = ss else {
        return Err("only global statespace supported".into());
    };
    Ok(StateSpace::Global)
}

trait LiftType {
    fn lift(self) -> Result<Type, String>;
}

use ptx_syntax::r#type::instruction::mov::section_0::Type as MovPtxType;
use ptx_syntax::r#type::instruction::mul::MulModeType;
use ptx_syntax::r#type::instruction::setp::section_0::Type as SetpPtxType;
use ptx_syntax::r#type::instruction::st::StWeakSsCopLevelCacheHintVecType;
use ptx_syntax::r#type::instruction::sub::SubType;
use crate::ir::Statement::DirectiveStatement;

impl LiftType for MovPtxType {
    fn lift(self) -> Result<Type, String> {
        match self {
            PtxType::U32 => Ok(Type::U32),
            PtxType::S32 => Ok(Type::S32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for SetpPtxType {
    fn lift(self) -> Result<Type, String> {
        match self {
            SetpPtxType::S32 => Ok(Type::S32),
            SetpPtxType::U32 => Ok(Type::U32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for StType {
    fn lift(self) -> Result<Type, String> {
        match self {
            StType::S32 => Ok(Type::S32),
            StType::U32 => Ok(Type::U32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for AddiType {
    fn lift(self) -> Result<Type, String> {
        match self {
            AddiType::S32 => Ok(Type::S32),
            AddiType::U32 => Ok(Type::U32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for SubtType {
    fn lift(self) -> Result<Type, String> {
        match self {
            SubtType::S32 => Ok(Type::S32),
            SubtType::U32 => Ok(Type::U32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for MultType {
    fn lift(self) -> Result<Type, String> {
        match self {
            MultType::S32 => Ok(Type::S32),
            MultType::U32 => Ok(Type::U32),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

impl LiftType for DataType {
    fn lift(self) -> Result<Type, String> {
        match self {
            DataType::B32 { .. } => Ok(Type::B32),
            DataType::U32 { .. } => Ok(Type::U32),
            DataType::S32 { .. } => Ok(Type::S32),
            DataType::Pred { .. } => Ok(Type::Pred),
            unsupported => Err(format!("unsupported PTX type: {unsupported:?}")),
        }
    }
}

fn lift_type<T: LiftType>(typ: T) -> Result<Type, String> {
    typ.lift()
}

fn lift_operand(operand: GeneralOperand) -> Result<Operand, String> {
    match operand {
        GeneralOperand::Single {
            operand: PtxOperand::Register {
                operand: register, ..
            },
            ..
        } => {
            if register.name == "%tid" {
                let dimension = match register.component.as_deref() {
                    Some("x") => Dim::X,
                    Some("y") => Dim::Y,
                    Some("z") => Dim::Z,
                    other => return Err(format!("unsupported %tid component: {other:?}")),
                };
                return Ok(Operand::Register(Register::Special(SpecialReg::Tid(
                    dimension,
                ))));
            }
            if register.name == "%ctaid" {
                let dimension = match register.component.as_deref() {
                    Some("x") => Dim::X,
                    Some("y") => Dim::Y,
                    Some("z") => Dim::Z,
                    other => return Err(format!("unsupported %tid component: {other:?}")),
                };
                return Ok(Operand::Register(Register::Special(SpecialReg::Ctaid(
                    dimension,
                ))));
            }
            Ok(Operand::Register(Register::Named(register.name)))
        }
        GeneralOperand::Single {
            operand: PtxOperand::Immediate {
                operand: immediate, ..
            },
            ..
        } => Ok(Operand::Immediate(lift_immediate(immediate)?)),
        unsupported => Err(format!("unsupported operand: {unsupported:?}")),
    }
}

fn lift_label(operand: GeneralOperand) -> Result<Label, String> {
    let GeneralOperand::Single {
        operand: PtxOperand::Symbol { name, .. },
        ..
    } = operand
    else {
        return Err("expected a symbol operand".into());
    };
    Ok(name)
}

fn lift_address(operand: AddressOperand) -> Result<Address, String> {
    match operand {
        AddressOperand::Offset {
            base: AddressBase::Variable { symbol, .. },
            offset: None,
            ..
        } => Ok(Address(symbol.val)),

        other => Err(format!("unsupported address: {other:?}")),
    }
}

fn lift_immediate(immediate: PtxImmediate) -> Result<Immediate, String> {
    let value = immediate
        .value
        .parse::<i64>()
        .map_err(|error| error.to_string())?;

    Ok(Immediate::Int(value))
}

fn lift_comparison(comparison: PtxCmpop) -> Result<Comparison, String> {
    match comparison {
        PtxCmpop::Ne => Ok(Comparison::Ne),
        unsupported => Err(format!("unsupported comparison: {unsupported:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::lift;
    use crate::ir::{
        Address, Block, Comparison, Dim, Directive, Guard, Immediate, Instruction, Kernel, Mode,
        Operand, Register, SpecialReg, StateSpace, Statement, Type,
    };
    use ptx_syntax::parse_ptx;

    #[test]
    fn lifts_noop_program() {
        let source = include_str!("../tests/cuda/noop/noop.ptx");
        let module = parse_ptx(source).expect("noop.ptx should parse");

        let Kernel(name, blocks, labels) = lift(module).expect("lifting failed");

        assert_eq!(name, "_Z4noopv");
        assert!(labels.is_empty());
        assert_eq!(blocks.len(), 1);

        let Block(statements) = &blocks[0];
        assert_eq!(statements.len(), 1);
        let return_statement = statements.first().expect("expected at least one quad");
        assert_eq!(
            return_statement,
            &Statement::InstructionStatement(None, Instruction::Ret)
        );
    }

    #[test]
    fn lifts_conditional_program() {
        let source = include_str!("../tests/cuda/conditional/conditional.ptx");
        let module = parse_ptx(source).expect("conditional.ptx should parse");

        let Kernel(name, blocks, labels) = lift(module).expect("lifting failed");

        assert_eq!(name, "_Z11conditionalv");

        assert_eq!(blocks.len(), 2);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels.get("$L__BB0_2"), Some(&1));

        let Block(first_block) = &blocks[0];
        assert_eq!(first_block.len(), 10);
        assert_eq!(
            first_block[0],
            Statement::DirectiveStatement(Directive::Reg(Type::Pred, "%p0".into()))
        );
        assert_eq!(
            first_block[1],
            Statement::DirectiveStatement(Directive::Reg(Type::Pred, "%p1".into()))
        );
        assert_eq!(
            first_block[2],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r0".into()))
        );
        assert_eq!(
            first_block[3],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r1".into()))
        );
        assert_eq!(
            first_block[4],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r2".into()))
        );
        assert_eq!(
            first_block[5],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r1".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))),
                ),
            )
        );
        assert_eq!(
            first_block[6],
            Statement::InstructionStatement(
                None,
                Instruction::Setp(
                    Comparison::Ne,
                    Type::S32,
                    Register::Named("%p1".into()),
                    Operand::Register(Register::Named("%r1".into())),
                    Operand::Immediate(Immediate::Int(0)),
                ),
            )
        );
        assert_eq!(
            first_block[7],
            Statement::InstructionStatement(
                Some(Guard(false, Register::Named("%p1".into()))),
                Instruction::Bra("$L__BB0_2".into()),
            )
        );
        assert_eq!(
            first_block[8],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r2".into()),
                    Operand::Immediate(Immediate::Int(1)),
                ),
            )
        );
        assert_eq!(
            first_block[9],
            Statement::InstructionStatement(
                None,
                Instruction::St(
                    StateSpace::Global,
                    Type::U32,
                    Address("g".into()),
                    Operand::Register(Register::Named("%r2".into())),
                ),
            )
        );

        let Block(second_block) = &blocks[1];
        assert_eq!(second_block.len(), 1);
        assert_eq!(
            second_block[0],
            Statement::InstructionStatement(None, Instruction::Ret)
        );
    }

    #[test]
    fn lifts_var_program() {
        let source = include_str!("../tests/cuda/var/var.ptx");
        let module = parse_ptx(source).expect("var.ptx should parse");

        let Kernel(name, blocks, labels) = lift(module).expect("lifting failed");

        assert_eq!(name, "_Z3varv");

        assert!(labels.is_empty());
        assert_eq!(blocks.len(), 1);

        let Block(statements) = &blocks[0];
        assert_eq!(statements.len(), 5);
        assert_eq!(
            statements[0],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r0".into()))
        );
        assert_eq!(
            statements[1],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r1".into()))
        );
        assert_eq!(
            statements[2],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r1".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))),
                ),
            )
        );
        assert_eq!(
            statements[3],
            Statement::InstructionStatement(
                None,
                Instruction::St(
                    StateSpace::Global,
                    Type::U32,
                    Address("g".into()),
                    Operand::Register(Register::Named("%r1".into())),
                ),
            )
        );
        assert_eq!(
            statements[4],
            Statement::InstructionStatement(None, Instruction::Ret)
        );
    }

    #[test]
    fn lifts_predicate_program() {
        let source = include_str!("../tests/cuda/predicate/predicate.ptx");
        let module = parse_ptx(source).expect("predicate.ptx should parse");

        let Kernel(name, blocks, labels) = lift(module).expect("lifting failed");

        assert_eq!(name, "_Z9predicatev");

        assert_eq!(blocks.len(), 2);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels.get("$L__BB0_2"), Some(&1));

        let Block(first_block) = &blocks[0];
        assert_eq!(first_block.len(), 12);
        assert_eq!(
            first_block[0],
            Statement::DirectiveStatement(Directive::Reg(Type::Pred, "%p0".into()))
        );
        assert_eq!(
            first_block[1],
            Statement::DirectiveStatement(Directive::Reg(Type::Pred, "%p1".into()))
        );
        assert_eq!(
            first_block[2],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r0".into()))
        );
        assert_eq!(
            first_block[3],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r1".into()))
        );
        assert_eq!(
            first_block[4],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r2".into()))
        );
        assert_eq!(
            first_block[5],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r3".into()))
        );
        assert_eq!(
            first_block[6],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r1".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))),
                ),
            )
        );
        assert_eq!(
            first_block[7],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r2".into()),
                    Operand::Register(Register::Special(SpecialReg::Ctaid(Dim::X))),
                ),
            )
        );
        assert_eq!(
            first_block[8],
            Statement::InstructionStatement(
                None,
                Instruction::Setp(
                    Comparison::Ne,
                    Type::S32,
                    Register::Named("%p1".into()),
                    Operand::Register(Register::Named("%r1".into())),
                    Operand::Register(Register::Named("%r2".into())),
                ),
            )
        );
        assert_eq!(
            first_block[9],
            Statement::InstructionStatement(
                Some(Guard(false, Register::Named("%p1".into()))),
                Instruction::Bra("$L__BB0_2".into()),
            )
        );
        assert_eq!(
            first_block[10],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r3".into()),
                    Operand::Immediate(Immediate::Int(-1077936128)),
                ),
            )
        );
        assert_eq!(
            first_block[11],
            Statement::InstructionStatement(
                None,
                Instruction::St(
                    StateSpace::Global,
                    Type::U32,
                    Address("g".into()),
                    Operand::Register(Register::Named("%r3".into())),
                ),
            )
        );

        let Block(second_block) = &blocks[1];
        assert_eq!(second_block.len(), 1);
        assert_eq!(
            second_block[0],
            Statement::InstructionStatement(None, Instruction::Ret)
        );
    }

    #[test]
    fn lifts_math_program() {
        let source = include_str!("../tests/cuda/math/math.ptx");
        let module = parse_ptx(source).expect("math.ptx should parse");

        let Kernel(name, blocks, labels) = lift(module).expect("lifting failed");

        assert_eq!(name, "_Z4mathv");

        assert!(labels.is_empty());
        assert_eq!(blocks.len(), 1);

        let Block(statements) = &blocks[0];
        assert_eq!(statements.len(), 15);
        assert_eq!(
            statements[0],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r0".into()))
        );
        assert_eq!(
            statements[1],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r1".into()))
        );
        assert_eq!(
            statements[2],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r2".into()))
        );
        assert_eq!(
            statements[3],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r3".into()))
        );
        assert_eq!(
            statements[4],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r4".into()))
        );
        assert_eq!(
            statements[5],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r5".into()))
        );
        assert_eq!(
            statements[6],
            Statement::DirectiveStatement(Directive::Reg(Type::B32, "%r6".into()))
        );
        assert_eq!(
            statements[7],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r1".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))),
                ),
            )
        );
        assert_eq!(
            statements[8],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r2".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::Y))),
                ),
            )
        );
        assert_eq!(
            statements[9],
            Statement::InstructionStatement(
                None,
                Instruction::Add(
                    Type::S32,
                    Register::Named("%r3".into()),
                    Operand::Register(Register::Named("%r1".into())),
                    Operand::Register(Register::Named("%r2".into())),
                ),
            )
        );
        assert_eq!(
            statements[10],
            Statement::InstructionStatement(
                None,
                Instruction::Mov(
                    Type::U32,
                    Register::Named("%r4".into()),
                    Operand::Register(Register::Special(SpecialReg::Tid(Dim::Z))),
                ),
            )
        );
        assert_eq!(
            statements[11],
            Statement::InstructionStatement(
                None,
                Instruction::Sub(
                    Type::S32,
                    Register::Named("%r5".into()),
                    Operand::Register(Register::Named("%r3".into())),
                    Operand::Register(Register::Named("%r4".into())),
                ),
            )
        );
        assert_eq!(
            statements[12],
            Statement::InstructionStatement(
                None,
                Instruction::Mul(
                    Mode::Lo,
                    Type::S32,
                    Register::Named("%r6".into()),
                    Operand::Register(Register::Named("%r5".into())),
                    Operand::Immediate(Immediate::Int(3)),
                ),
            )
        );
        assert_eq!(
            statements[13],
            Statement::InstructionStatement(
                None,
                Instruction::St(
                    StateSpace::Global,
                    Type::U32,
                    Address("g".into()),
                    Operand::Register(Register::Named("%r6".into())),
                ),
            )
        );
        assert_eq!(
            statements[14],
            Statement::InstructionStatement(None, Instruction::Ret)
        );
    }
}

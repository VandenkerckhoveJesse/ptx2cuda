use cpp_demangle::{DemangleOptions, Symbol as MangleSymbol};
use crate::cuda::{AssignStatement, CUDABuiltin, CompoundStatement, Decl, DeclarationStatement, Dimension, ExecutionSpaceSpecifier, Expression, FunctionDecl, Statement, TranslationUnitDecl, Type};
use crate::ir::{Block, Dim, Directive, Immediate, Instruction, Kernel, Operand, Register, SpecialReg, Statement as PtxStatement, Type as PtxType};

pub fn decompile(kernel: Kernel) -> Result<TranslationUnitDecl, String> {
    let Kernel(name, blocks, map) = kernel;

    let options = DemangleOptions::new().no_params().no_return_type();
    let mangled = MangleSymbol::new(&name[..])
        .expect("could not parse mangled name");
    let demangled = mangled.demangle_with_options(&options).unwrap();


    let mut statements :Vec<Statement> = vec![];
    for block in blocks {
        let Block(ptx_statements) = block;
        for statement in ptx_statements {
            match statement {
                PtxStatement::DirectiveStatement(directive) => {
                    match directive {
                        Directive::Reg(_type, register) => statements.push(Statement::DeclarationStatement(DeclarationStatement{
                            type_: convert_type(_type)?,
                            name: register,
                        }))
                    }
                },
                PtxStatement::InstructionStatement(guard, instr) => {
                    match instr {
                        Instruction::Add(_type, register, left, right) => statements.push(
                            Statement::AssignStatement(AssignStatement{
                                name: match register {
                                    Register::Named(name) => name,
                                    _ => return Err("mov destination must be a named register".into()),
                                },
                                value: Expression::Add {left: Box::from(convert_operand(left)?), right: Box::from(convert_operand(right)?) },
                            })
                        ),
                        Instruction::Sub(_, _, _, _) => {}
                        Instruction::Mul(_, _, _, _, _) => {}
                        Instruction::Bra(_) => {}
                        Instruction::Mov(_type, register, operand) => statements.push(
                            Statement::AssignStatement(AssignStatement{
                                name: match register {
                                    Register::Named(name) => name,
                                    _ => return Err("mov destination must be a named register".into()),
                                },
                                value: convert_operand(operand)?,
                            })),
                        Instruction::Setp(_, _, _, _, _) => {}
                        Instruction::St(state_space, _type, addr, op) => statements.push(
                            Statement::AssignStatement(AssignStatement{
                                name: addr.0,
                                value: convert_operand(op)?
                            })),
                        Instruction::Ret => statements.push(Statement::ReturnStatement)
                    }
                }
            }
        }
    }

    Ok(TranslationUnitDecl(vec![
        Decl::FunctionDecl(FunctionDecl {
            name: demangled,
            return_type: Type::Void,
            space: ExecutionSpaceSpecifier::GlobalSpecifier,
            statement: Statement::CompoundStatement(CompoundStatement(statements))
        })
    ]))
}

pub fn convert_type(_typ: PtxType) -> Result<Type, String> {
    match _typ {
        PtxType::B32 => Ok(Type::UnsignedInt),
        PtxType::U32 => Ok(Type::UnsignedInt),
        PtxType::S32 => Ok(Type::Int),
        PtxType::Pred => Ok(Type::Bool)
    }
}

pub fn convert_operand(operand: Operand) -> Result<Expression, String> {
    Ok(match operand {
        Operand::Register(Register::Named(name)) => Expression::VariableRef(name),
        Operand::Register(Register::Special(special)) => {
            let (builtin, dim) = match special {
                SpecialReg::Ctaid(dim) => (true, dim),
                SpecialReg::Tid(dim) => (false, dim),
            };
            let dim = match dim {
                Dim::X => Dimension::X,
                Dim::Y => Dimension::Y,
                Dim::Z => Dimension::Z,
            };
            Expression::CUDABuiltin(if builtin {
                CUDABuiltin::BlockIdx(dim)
            } else {
                CUDABuiltin::ThreadIdx(dim)
            })
        }
        Operand::Immediate(Immediate::Int(int)) => Expression::IntegerLiteral(int),
    })
}

#[cfg(test)]
mod tests {
    use crate::ir::{Address, Block, Dim, Directive, Immediate, Instruction, Kernel, Operand, Register, SpecialReg, StateSpace, Statement as PtxStatement, Type as PtxType};
    use std::collections::HashMap;
    use crate::cuda::{AssignStatement, CUDABuiltin, CompoundStatement, Decl, DeclarationStatement, Dimension, Expression, FunctionDecl, MemorySpaceSpecifier, Statement, TranslationUnitDecl, Type, VarDecl};
    use crate::cuda::ExecutionSpaceSpecifier::GlobalSpecifier;
    use crate::cuda::Statement::ReturnStatement;
    use super::decompile;


    #[test]
    fn decompile_noop() {
        let from_kernel = Kernel(
            "_Z4noopv".into(),
            vec![Block(vec![PtxStatement::InstructionStatement(None, Instruction::Ret)])],
            HashMap::new(),
        );
        let to_program = TranslationUnitDecl(vec![
            Decl::FunctionDecl(FunctionDecl{
                name: "noop".to_string(),
                return_type: Type::Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![Statement::ReturnStatement])) // While return statement is optional for CUDA, PTX always has return instruction
            })
        ]);

        let decompiled = decompile(from_kernel).expect("failed to decompile");

        assert_eq!(to_program, decompiled)
    }

    // decompile_assign shows an example that in real world would not be compiled because unused instruction
    // gets removed by compiler.
    #[test]
    fn decompile_assign() {
        let from_kernel = Kernel(
            "_Z3varv".into(),
            vec![Block(vec![
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r1".into())),
                PtxStatement::InstructionStatement(None, Instruction::Mov(PtxType::U32, Register::Named("r1".into()), Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))))),
                PtxStatement::InstructionStatement(None, Instruction::Ret)
            ])],
            HashMap::new(),
        );
        let to_program = TranslationUnitDecl(vec![
            Decl::FunctionDecl(FunctionDecl{
                name: "var".to_string(),
                return_type: Type::Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "r1".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r1".to_string(),
                        value: Expression::CUDABuiltin(CUDABuiltin::ThreadIdx(Dimension::X)),
                    })
                ]))
            })
        ]);

        let decompiled = decompile(from_kernel).expect("failed to decompile");

        assert_eq!(to_program, decompiled)
    }

    #[test]
    fn decompile_add() {
        let from_kernel = Kernel(
            "_Z3addv".into(),
            vec![Block(vec![
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r0".into())),
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r1".into())),
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r2".into())),
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r3".into())),
                PtxStatement::InstructionStatement(None, Instruction::Mov(PtxType::U32, Register::Named("r2".into()), Operand::Register(Register::Special(SpecialReg::Tid(Dim::X))))),
                PtxStatement::InstructionStatement(None, Instruction::Mov(PtxType::U32, Register::Named("r3".into()), Operand::Register(Register::Special(SpecialReg::Tid(Dim::Y))))),
                PtxStatement::InstructionStatement(None, Instruction::Add(PtxType::S32, Register::Named("r1".into()), Operand::Register(Register::Named("r2".into())), Operand::Register(Register::Named("r3".into())))),
                PtxStatement::InstructionStatement(None, Instruction::Ret)
            ])],
            HashMap::new()
        );
        let to_program = TranslationUnitDecl(vec![
            Decl::FunctionDecl(FunctionDecl{
                name: "add".to_string(),
                return_type: Type::Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "r1".to_string(),
                    }),
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "r2".to_string(),
                    }),
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "r3".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r2".to_string(),
                        value: Expression::CUDABuiltin(CUDABuiltin::ThreadIdx(Dimension::X)),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r3".to_string(),
                        value: Expression::CUDABuiltin(CUDABuiltin::ThreadIdx(Dimension::Y)),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r1".to_string(),
                        value: Expression::Add{left: Box::from(Expression::VariableRef("r2".into())), right: Box::from(Expression::VariableRef("r3".into()))},
                    }),
                    ReturnStatement
                ]))
            })
        ]);

        let decompiled = decompile(from_kernel).expect("failed to decompile");

        assert_eq!(to_program, decompiled)
    }

    #[test]
    fn decompile_global() {
        let from_kernel = Kernel(
            "_Z6globalv".into(),
            vec![Block(vec![
                PtxStatement::DirectiveStatement(Directive::Reg(PtxType::B32, "r1".into())),
                PtxStatement::InstructionStatement(None, Instruction::Mov(PtxType::U32, Register::Named("r1".into()), Operand::Immediate(Immediate::Int(1)))),
                PtxStatement::InstructionStatement(None, Instruction::St(StateSpace::Global, PtxType::U32, Address("[g]".into()), Operand::Register(Register::Named("r1".into())))),
                PtxStatement::InstructionStatement(None, Instruction::Ret)
            ])],
            HashMap::new()
        );
        let to_program = TranslationUnitDecl(vec![
            Decl::VarDecl(VarDecl{
                name: "g".to_string(),
                val_type: Type::Int,
                space: MemorySpaceSpecifier::DeviceSpecifier,
            }),
            Decl::FunctionDecl(FunctionDecl{
                name: "global".to_string(),
                return_type: Type::Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::Int,
                        name: "r1".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r1".to_string(),
                        value: Expression::IntegerLiteral(1),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "g".to_string(),
                        value: Expression::VariableRef("g".into()),
                    }),
                    ReturnStatement
                ]))
            })
        ]);

        let decompiled = decompile(from_kernel).expect("failed to decompile");

        assert_eq!(to_program, decompiled)
    }

    #[test]
    fn decompile_predicate() {
        let source = include_str!("../tests/cuda/predicate/predicate.ptx");
        let module = ptx_syntax::parse_ptx(source).expect("predicate.ptx should parse");
        let kernel = crate::lift::lift(module).expect("lifting failed");
        let decompiled = decompile(kernel).expect("failed to decompile");

        println!("{decompiled:#?}");
    }
}

use genco::prelude::*;
use crate::cuda::*;

impl Type {
    fn to_str(&self) -> &str {
        match self {
            Type::Bool => "bool",
            Type::Void => "void",
            Type::Int => "int",
            Type::Float => "float",
            Type::UnsignedInt => "unsigned int",
        }
    }
}

impl ExecutionSpaceSpecifier {
    fn to_str(&self) -> &str {
        match self {
            ExecutionSpaceSpecifier::GlobalSpecifier => "__global__"
        }
    }
}

impl MemorySpaceSpecifier {
    fn to_str(&self) -> &str {
        match self {
            MemorySpaceSpecifier::DeviceSpecifier => "__device__"
        }
    }
}

impl TranslationUnitDecl {
    fn to_tokens(&self) -> c::Tokens {
        quote! {
            $(for d in &self.0 join ($['\r']) => $(d.to_tokens()))
        }
    }
}

impl Decl {
    fn to_tokens(&self) -> c::Tokens {
        match self {
            Decl::FunctionDecl(f) => f.to_tokens(),
            Decl::VarDecl(v) => v.to_tokens()
        }
    }
}

impl FunctionDecl {
    fn to_tokens(&self) -> c::Tokens {
        quote!{
            $(self.space.to_str()) $(self.return_type.to_str()) $(&self.name)() $(self.statement.to_tokens())
        }
    }
}

impl VarDecl {
    fn to_tokens(&self) -> c::Tokens {
        quote!{
            $(self.space.to_str()) $(self.val_type.to_str()) $(&self.name);
        }
    }
}

impl Statement {
    fn to_tokens(&self) -> c::Tokens {
        match self {
            Statement::AssignStatement(a) => a.to_tokens(),
            Statement::CompoundStatement(s) =>  s.to_tokens(),
            Statement::IfStatement(i) => i.to_tokens(),
            Statement::DeclarationStatement(d) => d.to_tokens(),
            Statement::ReturnStatement => quote!(return;)
        }
    }
}

impl AssignStatement {
    fn to_tokens(&self) -> c::Tokens {
        quote!(
            $(&self.name) = $(self.value.to_tokens());
        )
    }
}

impl CompoundStatement {
    fn to_tokens(&self) -> c::Tokens {
        quote!(
            {
                  $(for statement in &self.0 join ($['\r']) => $(statement.to_tokens()))
            }
        )
    }
}

impl IfStatement {
    fn to_tokens(&self) -> c::Tokens {
        quote!(
            if $(self.cond.to_tokens()) $(self.then.to_tokens())
            $(if let Some(else_branch) = &self._else {
                else $(else_branch.to_tokens())
            }))
    }
}

impl DeclarationStatement {
    fn to_tokens(&self) -> c::Tokens {
        quote!($(self.type_.to_str()) $(&self.name);)
    }
}

impl Expression {
    fn to_tokens(&self) -> c::Tokens {
        match self {
            Expression::Add {left, right} =>   quote!($(left.to_tokens()) + $(right.to_tokens())),
            Expression::Subtract {left, right} =>   quote!($(left.to_tokens()) - $(right.to_tokens())),
            Expression::Multiply {left, right} =>   quote!($(left.to_tokens()) * $(right.to_tokens())),
            Expression::CUDABuiltin(c) => c.to_tokens(),
            Expression::IntegerLiteral(i) => quote!($(*i)),
            Expression::UnsignedIntegerLiteral(u) => quote!($(*u)u),
            Expression::FloatLiteral(f) => quote!($(format!("{f:?}f"))),
            Expression::Comparison { operator, left, right } => quote!(($(left.to_tokens()) $(operator.to_tokens()) $(right.to_tokens()))),
            Expression::VariableRef(name) => {quote!($(name))}
        }
    }
}

impl CUDABuiltin {
    fn to_tokens(&self) -> c::Tokens {
        match &self {
            CUDABuiltin::ThreadIdx(dim) => quote!(threadIdx.$(dim.to_tokens())),
            CUDABuiltin::BlockIdx(dim) => quote!(blockIdx.$(dim.to_tokens()))
        }
    }
}

impl Dimension {
    fn to_tokens(&self) -> c::Tokens {
        match self {
            Dimension::X => quote!(x),
            Dimension::Y => quote!(y),
            Dimension::Z => quote!(z),
        }
    }
}

impl ComparisonOperator {
    fn to_tokens(&self) -> c::Tokens {
        match &self { ComparisonOperator::Equal => quote!(==) }
    }
}
#[cfg(test)]
mod tests {
    use crate::cuda::{AssignStatement, CUDABuiltin, ComparisonOperator, CompoundStatement, Decl, DeclarationStatement, Dimension, Expression, FunctionDecl, IfStatement, MemorySpaceSpecifier, Statement, TranslationUnitDecl, Type, VarDecl};
    use crate::cuda::CUDABuiltin::{BlockIdx, ThreadIdx};
    use crate::cuda::ExecutionSpaceSpecifier::GlobalSpecifier;
    use crate::cuda::Type::Void;
    use crate::ir::Comparison;

    #[test]
    fn emit_noop_program() {
        let program = TranslationUnitDecl(vec![
            Decl::FunctionDecl(FunctionDecl{
                name: "noop".into(),
                return_type: Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![]))
            }),
        ]);
        let output = program
            .to_tokens()
            .to_file_string()
            .expect("failed to render CUDA");

        let expected = "__global__ void noop() {}";
        assert_eq!(output.trim_end(), expected.trim_end());
    }

    #[test]
    fn emit_conditional_program() {
        let program = TranslationUnitDecl(vec![
            Decl::VarDecl(VarDecl{
                name: "g".into(),
                val_type: Type::Int,
                space: MemorySpaceSpecifier::DeviceSpecifier,
            }),
            Decl::FunctionDecl(FunctionDecl{
                name: "conditional".into(),
                return_type: Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::IfStatement(IfStatement{
                        cond: Expression::Comparison {
                            operator: ComparisonOperator::Equal,
                            left: Box::new(Expression::CUDABuiltin(CUDABuiltin::ThreadIdx(Dimension::X))),
                            right: Box::new(Expression::IntegerLiteral(0)),
                        },
                        then: Box::from(Statement::AssignStatement(AssignStatement{
                            name: "g".into(),
                            value: Expression::IntegerLiteral(1)
                        })),
                        _else: None
                    }),
                ])),
            })
        ]);
        let output = program
            .to_tokens()
            .to_file_string()
            .expect("failed to render CUDA");

        let expected = concat!(
            "__device__ int g;\n",
            "__global__ void conditional() {\n",
            "    if (threadIdx.x == 0) g = 1;\n",
            "}",
        );
        assert_eq!(output.trim_end(), expected.trim_end());
    }

    #[test]
    fn emit_var_program() {
        let program = TranslationUnitDecl(vec![
            Decl::VarDecl(VarDecl{
                name: "g".into(),
                val_type: Type::UnsignedInt,
                space: MemorySpaceSpecifier::DeviceSpecifier,
            }),
            Decl::FunctionDecl(FunctionDecl{
                name: "var".into(),
                return_type: Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "r1".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "r1".to_string(),
                        value: Expression::CUDABuiltin(CUDABuiltin::ThreadIdx(Dimension::X)),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "g".to_string(),
                        value: Expression::VariableRef("r1".into()),
                    }),
                    Statement::ReturnStatement
                ])),
            })
        ]);
        let output = program
            .to_tokens()
            .to_file_string()
            .expect("failed to render CUDA");

        let expected = concat!(
        "__device__ unsigned int g;\n",
        "__global__ void var() {\n",
        "    unsigned int r1;\n",
        "    r1 = threadIdx.x;\n",
        "    g = r1;\n",
        "    return;\n",
        "}",
        );
        assert_eq!(output.trim_end(), expected.trim_end());
    }

    #[test]
    fn emit_predicate_program() {
        let program = TranslationUnitDecl(vec![
            Decl::VarDecl(VarDecl{
                name: "g".into(),
                val_type: Type::Float,
                space: MemorySpaceSpecifier::DeviceSpecifier,
            }),
            Decl::FunctionDecl(FunctionDecl{
                name: "predicate".into(),
                return_type: Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::Bool,
                        name: "p1".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "p1".to_string(),
                        value: Expression::Comparison { operator: ComparisonOperator::Equal, left: Box::from(Expression::CUDABuiltin(ThreadIdx(Dimension::X))), right: Box::from(Expression::CUDABuiltin(BlockIdx(Dimension::X)))},
                    }),
                    Statement::IfStatement(IfStatement{
                        cond: Expression::VariableRef("p1".into()),
                        then: Box::new(Statement::CompoundStatement(CompoundStatement(vec![
                            Statement::AssignStatement(AssignStatement{
                                name: "g".to_string(),
                                value: Expression::FloatLiteral(-1.5),
                            })
                        ]))),
                        _else: None,
                    }),
                ])),
            })
        ]);
        let output = program
            .to_tokens()
            .to_file_string()
            .expect("failed to render CUDA");

        let expected = concat!(
        "__device__ float g;\n",
        "__global__ void predicate() {\n",
        "    bool p1;\n",
        "    p1 = (threadIdx.x == blockIdx.x);\n",
        "    if (p1) {\n",
        "        g = -1.5f;\n",
        "    }\n",
        "}",
        );
        assert_eq!(output.trim_end(), expected.trim_end());
    }

    #[test]
    fn emit_math_program() {
        let program = TranslationUnitDecl(vec![
            Decl::VarDecl(VarDecl{
                name: "g".into(),
                val_type: Type::UnsignedInt,
                space: MemorySpaceSpecifier::DeviceSpecifier,
            }),
            Decl::FunctionDecl(FunctionDecl{
                name: "math".into(),
                return_type: Void,
                space: GlobalSpecifier,
                statement: Statement::CompoundStatement(CompoundStatement(vec![
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "sum".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "sum".to_string(),
                        value: Expression::Add {left: Box::from(Expression::CUDABuiltin(ThreadIdx(Dimension::X))), right: Box::from(Expression::CUDABuiltin(ThreadIdx(Dimension::Y)))},
                    }),
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "difference".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "difference".to_string(),
                        value: Expression::Subtract {left: Box::from(Expression::VariableRef("sum".into())), right: Box::from(Expression::CUDABuiltin(ThreadIdx(Dimension::Z)))},
                    }),
                    Statement::DeclarationStatement(DeclarationStatement{
                        type_: Type::UnsignedInt,
                        name: "product".to_string(),
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "product".to_string(),
                        value: Expression::Multiply {left: Box::from(Expression::VariableRef("difference".into())), right: Box::from(Expression::UnsignedIntegerLiteral(3))},
                    }),
                    Statement::AssignStatement(AssignStatement{
                        name: "g".to_string(),
                        value: Expression::VariableRef("product".into()),
                    })
                ])),
            })
        ]);
        let output = program
            .to_tokens()
            .to_file_string()
            .expect("failed to render CUDA");

        let expected = concat!(
        "__device__ unsigned int g;\n",
        "__global__ void math() {\n",
        "    unsigned int sum;\n",
        "    sum = threadIdx.x + threadIdx.y;\n",
        "    unsigned int difference;\n",
        "    difference = sum - threadIdx.z;\n",
        "    unsigned int product;\n",
        "    product = difference * 3u;\n",
        "    g = product;\n",
        "}",
        );
        assert_eq!(output.trim_end(), expected.trim_end());
    }
}

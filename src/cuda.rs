#[derive(Debug, PartialEq)]
pub enum Type {
    Bool,
    Int,
    UnsignedInt,
    Void,
    Float
}

#[derive(Debug, PartialEq)]
pub struct TranslationUnitDecl (pub Vec<Decl>);
#[derive(Debug, PartialEq)]
pub enum Decl {
    FunctionDecl(FunctionDecl),
    VarDecl(VarDecl),
}

#[derive(Debug, PartialEq)]
pub struct FunctionDecl {
    pub name: String,
    pub return_type: Type,
    pub space: ExecutionSpaceSpecifier,
    pub statement: Statement
}

#[derive(Debug, PartialEq)]
pub struct VarDecl{
    pub name: String,
    pub val_type: Type,
    pub space: MemorySpaceSpecifier
}

#[derive(Debug, PartialEq)]
pub enum ExecutionSpaceSpecifier {
    GlobalSpecifier
}

#[derive(Debug, PartialEq)]
pub enum MemorySpaceSpecifier {
    DeviceSpecifier
}

#[derive(Debug, PartialEq)]
pub enum Statement{
    AssignStatement(AssignStatement),
    CompoundStatement(CompoundStatement),
    DeclarationStatement(DeclarationStatement),
    IfStatement(IfStatement),
    ReturnStatement
}

#[derive(Debug, PartialEq)]
pub struct AssignStatement {
    pub(crate) name: String,
    pub(crate) value: Expression,
}

#[derive(Debug, PartialEq)]
pub struct CompoundStatement(pub Vec<Statement>);

#[derive(Debug, PartialEq)]
pub struct DeclarationStatement {
    pub(crate) type_: Type,
    pub(crate) name: String,
}

#[derive(Debug, PartialEq)]
pub struct IfStatement {
    pub(crate) cond: Expression,
    pub(crate) then: Box<Statement>,
    pub(crate) _else: Option<Box<Statement>>
}

#[derive(Debug, PartialEq)]
pub enum Expression {
    CUDABuiltin(CUDABuiltin),
    IntegerLiteral(i64),
    UnsignedIntegerLiteral(u32),

    FloatLiteral(f64),
    VariableRef(String),

    Add {
        left: Box<Expression>,
        right: Box<Expression>
    },
    Subtract {
        left: Box<Expression>,
        right: Box<Expression>
    },
    Multiply {
        left: Box<Expression>,
        right: Box<Expression>
    },
    Comparison {
        operator: ComparisonOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    }
}

#[derive(Debug, PartialEq)]
pub enum ComparisonOperator {
    Equal
}

#[derive(Debug, PartialEq)]
pub enum CUDABuiltin {
    BlockIdx(Dimension),
    ThreadIdx(Dimension)
}

#[derive(Debug, PartialEq)]
pub enum Dimension {
    X, Y, Z
}
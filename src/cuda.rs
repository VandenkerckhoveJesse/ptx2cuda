pub enum Type {
    Bool,
    Int,
    UnsignedInt,
    Void,
    Float
}

pub struct TranslationUnitDecl (pub Vec<Decl>);

pub enum Decl {
    FunctionDecl(FunctionDecl),
    VarDecl(VarDecl),
}

pub struct FunctionDecl {
    pub name: String,
    pub return_type: Type,
    pub space: ExecutionSpaceSpecifier,
    pub statement: Statement
}

pub struct VarDecl{
    pub name: String,
    pub val_type: Type,
    pub space: MemorySpaceSpecifier
}


pub enum ExecutionSpaceSpecifier {
    GlobalSpecifier
}

pub enum MemorySpaceSpecifier {
    DeviceSpecifier
}

pub enum Statement{
    AssignStatement(AssignStatement),
    CompoundStatement(CompoundStatement),
    DeclarationStatement(DeclarationStatement),
    IfStatement(IfStatement),
    ReturnStatement
}

pub struct AssignStatement {
    pub(crate) name: String,
    pub(crate) value: Expression,
}

pub struct CompoundStatement(pub Vec<Statement>);

pub struct DeclarationStatement {
    pub(crate) type_: Type,
    pub(crate) name: String,
    pub(crate) initializer : Option<Expression>
}

pub struct IfStatement {
    pub(crate) cond: Expression,
    pub(crate) then: Box<Statement>,
    pub(crate) _else: Option<Box<Statement>>
}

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

pub enum ComparisonOperator {
    Equal
}

pub enum CUDABuiltin {
    BlockIdx(Dimension),
    ThreadIdx(Dimension)
}

pub enum Dimension {
    X, Y, Z
}
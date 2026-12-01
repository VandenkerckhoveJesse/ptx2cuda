/*
Generate a control-flow graph (CFG). With nodes showing instructions and directed edges that
execution can jump to other instructions.
 */
use ptx_syntax::r#type::Instruction;

struct NodeId(usize);

struct ControlFlowGraph {
    nodes: Vec<Node>,
    edges: Vec<Edge>
}

struct Node {
    instructions: Vec<Instruction>
}

struct Edge {
    from: NodeId,
    to: NodeId
}
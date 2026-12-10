// Plain syntax tree.
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    In,
    Contains,
    StartsWith,
    EndsWith,
    Touches,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    Empty,
    Even,
    Odd,
    Nothing,
    Type(String),
    Below,
    Above,
    OffScreen,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputMode {
    Held,
    Pressed,
    Released,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Num(f64),
    Str(String),
    Interp(Vec<Expr>),
    Bool(bool),
    Nothing,
    List(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Var(String),
    Prop(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Is(Box<Expr>, Check),
    Between(Box<Expr>, Box<Expr>, Box<Expr>),
    Key(String, InputMode),
    Mouse(InputMode),
    RandomNum(Box<Expr>, Box<Expr>),
    RandomItem(Box<Expr>),
    Lambda(Rc<FuncDef>),
    DbAll(Box<Expr>, Box<Expr>),
}

#[derive(Debug)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<Rc<str>>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
    Forward,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub line: usize,
    pub kind: S,
}

#[derive(Debug, Clone, Default)]
pub struct Style {
    pub color: Option<Expr>,
    pub background: Option<Expr>,
    pub size: Option<Expr>,
    pub bold: bool,
    pub italic: bool,
    pub small: bool,
    pub large: bool,
    pub placeholder: Option<Expr>,
    pub width: Option<Expr>,
    pub strike_when: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum Widget {
    Title(Expr, Style),
    Text(Expr, Style),
    Button(Expr, Style, Vec<Stmt>),
    TextField(Expr, Style, Option<Vec<Stmt>>),
    TextArea(Expr, Style),
    Checkbox(Option<Expr>, Expr, Style),
    Toggle(Expr, Expr, Style),
    Slider(Expr, Expr, Expr, Expr, Style),
    Dropdown(Expr, Expr, Expr, Style),
    Row(Vec<Stmt>, Style),
    Column(Vec<Stmt>, Style),
    Card(Vec<Stmt>, Style),
    Scroll(Vec<Stmt>),
    Spacer(Option<Expr>),
    Divider,
    Image(Expr, Option<(Expr, Expr)>),
    Progress(Expr, Style),
    Link(Expr, Expr),
}

#[derive(Debug, Clone)]
pub enum Draw {
    Text(Expr, Expr, Expr, Option<Expr>, Option<Expr>),
    Rect(Expr, Expr, Expr, Expr, Option<Expr>, bool),
    Circle(Expr, Expr, Expr, Option<Expr>, bool),
    Line(Expr, Expr, Expr, Expr, Option<Expr>, Option<Expr>),
    Image(Expr, Expr, Expr, Option<(Expr, Expr)>),
}

#[derive(Debug, Clone)]
pub struct SpriteSpec {
    pub name: Option<String>,
    pub image: Option<Expr>,
    pub shape: Option<String>,
    pub size: Option<(Expr, Expr)>,
    pub color: Option<Expr>,
    pub at: Option<(Expr, Expr)>,
}

#[derive(Debug, Clone)]
pub struct Spec3D {
    pub name: Option<String>,
    pub shape: String,
    pub size: Vec<Expr>,
    pub color: Option<Expr>,
    pub at: Option<[Expr; 3]>,
    pub model: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum S {
    Set(Expr, Expr),
    Remember(String, Expr),
    Say(Vec<Expr>),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    Times(Expr, Vec<Stmt>),
    While(Expr, Vec<Stmt>, bool),
    Forever(Vec<Stmt>),
    ForEach(String, Option<String>, Expr, Vec<Stmt>),
    ForRange(String, Expr, Expr, Option<Expr>, Vec<Stmt>),
    Change(Change, Expr, Expr),
    Remove(Expr, Expr),
    Insert(Expr, Expr, Option<Expr>),
    Sort(Expr, Option<String>, bool),
    Reverse(Expr),
    Shuffle(Expr),
    MakeList(String, Vec<Expr>),
    MakeMap(String, Vec<(String, Expr)>),
    Func(Rc<FuncDef>),
    Return(Option<Expr>),
    Break,
    Continue,
    Quit,
    Ask(Expr, Expr),
    ReadFile(Expr, Expr),
    WriteFile(Expr, Expr, bool),
    DeleteFile(Expr),
    Wait(Expr, f64),
    Use(String),
    Try(Vec<Stmt>, Vec<Stmt>),
    Fail(Expr),
    Expr(Expr),
    // windows, games
    Window(Expr, Option<(Expr, Expr)>),
    LoadImage(Expr, String),
    LoadSound(Expr, String),
    MakeSprite(SpriteSpec),
    EveryFrame(Vec<Stmt>),
    Every(Expr, Vec<Stmt>),
    WhenKey(String, Vec<Stmt>),
    WhenMouse(Vec<Stmt>),
    Move(Expr, Dir, Expr, bool),
    MoveTo(Expr, Expr, Expr, Option<Expr>),
    Turn(Expr, Expr, bool, bool),
    KeepInside(Expr),
    Play(Expr, bool),
    StopSounds,
    Shake,
    ShowMessage(Expr),
    HideMessage,
    StopGame,
    ResumeGame,
    StartGame,
    Draw(Draw),
    Background(Expr),
    // apps
    Screen(Expr, Option<String>, Vec<Stmt>),
    Theme(String),
    StartApp,
    Widget(Widget),
    GoTo(Expr),
    // web
    Route(Option<String>, Expr, Vec<Stmt>),
    Reply(Expr, Option<String>, Option<Expr>, bool, bool),
    ServeFiles(Expr),
    StartServer(Option<Expr>),
    // database
    OpenDb(Expr, String),
    DbSave(Expr, Expr, Expr),
    DbDelete(Expr, Expr, Expr),
    DbClear(Expr, Expr),
    // physics and 3d
    Flag(Expr, String),
    Make3D(Spec3D),
    LoadModel(Expr, String),
    Camera(Option<[Expr; 3]>, Option<[Expr; 3]>),
    CameraFollow(Expr, Option<[Expr; 3]>),
}

/// Funções puras ou com estado local já cobertas por este núcleo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Function {
    Sin,
    Cos,
    Tan,
    Ln,
    Log,
    Sqrt,
    Rand,
    Round,
    Abs,
    Pi,
    Mod,
    ArcSin,
    ArcCos,
    ArcTan,
    ArcTan2,
    Exp,
    Power,
    Floor,
    Ceil,
    Max,
    Min,
    True,
    False,
    Length,
    Letter,
    Subtext,
    Join,
    Join3,
    Regex,
    ListItem,
    Contains,
    IndexOfItem,
    NumberOfItems,
    DictionaryValue,
    DictionaryContains,
    DictionarySize,
    IfThenElse,
    Flatten,
    MultiFingerX,
    MultiFingerY,
    MultiFingerTouched,
    IndexCurrentTouch,
}

impl Function {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "SIN" => Self::Sin,
            "COS" => Self::Cos,
            "TAN" => Self::Tan,
            "LN" => Self::Ln,
            "LOG" => Self::Log,
            "SQRT" => Self::Sqrt,
            "RAND" => Self::Rand,
            "ROUND" => Self::Round,
            "ABS" => Self::Abs,
            "PI" => Self::Pi,
            "MOD" => Self::Mod,
            "ARCSIN" => Self::ArcSin,
            "ARCCOS" => Self::ArcCos,
            "ARCTAN" => Self::ArcTan,
            "ARCTAN2" => Self::ArcTan2,
            "EXP" => Self::Exp,
            "POWER" => Self::Power,
            "FLOOR" => Self::Floor,
            "CEIL" => Self::Ceil,
            "MAX" => Self::Max,
            "MIN" => Self::Min,
            "TRUE" => Self::True,
            "FALSE" => Self::False,
            "LENGTH" => Self::Length,
            "LETTER" => Self::Letter,
            "SUBTEXT" => Self::Subtext,
            "JOIN" => Self::Join,
            "JOIN3" => Self::Join3,
            "REGEX" => Self::Regex,
            "LIST_ITEM" => Self::ListItem,
            "CONTAINS" => Self::Contains,
            "INDEX_OF_ITEM" => Self::IndexOfItem,
            "NUMBER_OF_ITEMS" => Self::NumberOfItems,
            "DICTIONARY_VALUE" => Self::DictionaryValue,
            "DICTIONARY_CONTAINS" => Self::DictionaryContains,
            "DICTIONARY_SIZE" => Self::DictionarySize,
            "IF_THEN_ELSE" => Self::IfThenElse,
            "FLATTEN" => Self::Flatten,
            "MULTI_FINGER_X" => Self::MultiFingerX,
            "MULTI_FINGER_Y" => Self::MultiFingerY,
            "MULTI_FINGER_TOUCHED" => Self::MultiFingerTouched,
            "INDEX_CURRENT_TOUCH" => Self::IndexCurrentTouch,
            _ => return None,
        })
    }

    pub const fn arity(self) -> Option<usize> {
        match self {
            Self::Pi | Self::True | Self::False => Some(0),
            Self::Sin
            | Self::Cos
            | Self::Tan
            | Self::Ln
            | Self::Log
            | Self::Sqrt
            | Self::Round
            | Self::Abs
            | Self::ArcSin
            | Self::ArcCos
            | Self::ArcTan
            | Self::Exp
            | Self::Floor
            | Self::Ceil
            | Self::Length
            | Self::NumberOfItems
            | Self::DictionarySize
            | Self::Flatten
            | Self::MultiFingerX
            | Self::MultiFingerY
            | Self::MultiFingerTouched
            | Self::IndexCurrentTouch => Some(1),
            Self::Rand
            | Self::Mod
            | Self::ArcTan2
            | Self::Power
            | Self::Max
            | Self::Min
            | Self::Letter
            | Self::Join
            | Self::Regex
            | Self::ListItem
            | Self::Contains
            | Self::IndexOfItem
            | Self::DictionaryValue
            | Self::DictionaryContains => Some(2),
            Self::Subtext | Self::Join3 | Self::IfThenElse => Some(3),
        }
    }

    pub const fn is_deterministic(self) -> bool {
        !matches!(
            self,
            Self::Rand
                | Self::DictionaryValue
                | Self::DictionaryContains
                | Self::DictionarySize
                | Self::ArcTan2
                | Self::MultiFingerX
                | Self::MultiFingerY
                | Self::MultiFingerTouched
                | Self::IndexCurrentTouch
        )
    }
}

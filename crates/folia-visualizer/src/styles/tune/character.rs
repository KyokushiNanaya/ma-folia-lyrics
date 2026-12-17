// Tune's eight characters and their stable identifiers.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Character {
    Original,
    Chatgpt,
    Claude,
    Deepseek,
    Gemini,
    Folia,
    Kimi,
    Glm,
}

impl Character {
    pub fn id(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Chatgpt => "chatgpt",
            Self::Claude => "claude",
            Self::Deepseek => "deepseek",
            Self::Gemini => "gemini",
            Self::Folia => "folia",
            Self::Kimi => "kimi",
            Self::Glm => "glm",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "original" => Some(Self::Original),
            "chatgpt" => Some(Self::Chatgpt),
            "claude" => Some(Self::Claude),
            "deepseek" => Some(Self::Deepseek),
            "gemini" => Some(Self::Gemini),
            "folia" => Some(Self::Folia),
            "kimi" => Some(Self::Kimi),
            "glm" => Some(Self::Glm),
            _ => None,
        }
    }
}

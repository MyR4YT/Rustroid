use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    Xml(String),
    Zip(String),
    Io(String),
    MissingCodeXml,
    MissingScenes,
    InvalidReference(String),
    MissingVariableName(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(message) => write!(formatter, "XML inválido: {message}"),
            Self::Zip(message) => write!(formatter, "ZIP inválido: {message}"),
            Self::Io(message) => write!(formatter, "I/O: {message}"),
            Self::MissingCodeXml => formatter.write_str("o arquivo .catrobat não contém code.xml"),
            Self::MissingScenes => formatter.write_str(
                "formato legado sem <scenes>: a conversão ainda não foi portada",
            ),
            Self::InvalidReference(reference) => {
                write!(formatter, "referência XStream inválida: {reference}")
            }
            Self::MissingVariableName(reference) => {
                write!(formatter, "definição sem nome para a referência: {reference}")
            }
        }
    }
}

impl Error for ProjectError {}

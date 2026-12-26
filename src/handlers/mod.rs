pub mod api;

use crate::error::AppError;

pub fn status_code(error: &AppError) -> u16 {
    error.status_code()
}

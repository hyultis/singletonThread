#[derive(Copy, Clone, Debug)]
pub enum Loop
{
	NO,
	ONE,
	YES
}

impl From<bool> for Loop
{
	fn from(value: bool) -> Self {
		value.then(|| Loop::YES).unwrap_or(Loop::NO)
	}
}

/// state shared with the thread, always read and written under the same lock:
/// the thread decides to stop (`running = false`) and the launcher decides to
/// delay or launch from the same snapshot, so a delayed run cannot be lost
#[derive(Debug)]
pub struct LoopState
{
	pub mode: Loop,
	pub running: bool,
}

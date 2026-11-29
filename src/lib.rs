//! Run a user function on a thread following the singleton pattern: at most one
//! execution at a time, a new run can only start once the previous one is finished.
//!
//! # Launch once
//!
//! ```
//! use singletonThread::SingletonThread;
//!
//! let mut runs = 0;
//! let mut worker = SingletonThread::new(move || {
//!     runs += 1;
//!     println!("run {runs}");
//! });
//!
//! assert!(worker.thread_launch());
//! // already running: refused (unless the run is already over)
//! worker.thread_launch();
//! worker.wait().unwrap();
//! ```
//!
//! # Loop with a frame rate, then stop
//!
//! ```
//! use std::sync::Arc;
//! use std::sync::atomic::{AtomicU32, Ordering};
//! use std::thread::sleep;
//! use std::time::Duration;
//! use singletonThread::SingletonThread;
//!
//! let frames = Arc::new(AtomicU32::new(0));
//! let frames_in_thread = frames.clone();
//! let mut worker = SingletonThread::new(move || {
//!     frames_in_thread.fetch_add(1, Ordering::SeqCst);
//! });
//! worker.duration_setFPS(100); // at most one run every 10 ms
//! worker.loop_set(true);
//! worker.thread_launch();
//!
//! sleep(Duration::from_millis(50));
//! worker.wait().unwrap(); // stops the loop after the current run
//! assert!(frames.load(Ordering::SeqCst) >= 1);
//! ```
//!
//! # Delayed run and filter
//!
//! `thread_launch_delayable()` marks one extra run when the thread is busy, and the
//! filter given to `newFiltered()` decides if a launch is allowed.
//!
//! ```
//! use std::sync::Arc;
//! use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
//! use std::thread::sleep;
//! use std::time::Duration;
//! use singletonThread::SingletonThread;
//!
//! let runs = Arc::new(AtomicU32::new(0));
//! let runs_in_thread = runs.clone();
//! let enabled = Arc::new(AtomicBool::new(true));
//! let enabled_in_filter = enabled.clone();
//! let mut worker = SingletonThread::newFiltered(move || {
//!     sleep(Duration::from_millis(20));
//!     runs_in_thread.fetch_add(1, Ordering::SeqCst);
//! }, move || enabled_in_filter.load(Ordering::SeqCst));
//!
//! assert!(worker.thread_launch());
//! // busy: one extra run is marked, a second call does not stack
//! assert!(!worker.thread_launch_delayable());
//! assert!(!worker.thread_launch_delayable());
//! while runs.load(Ordering::SeqCst) < 2 { sleep(Duration::from_millis(1)); }
//! worker.wait().unwrap();
//! assert_eq!(runs.load(Ordering::SeqCst), 2);
//!
//! // the filter refuses: nothing is launched
//! enabled.store(false, Ordering::SeqCst);
//! assert!(!worker.thread_launch());
//! ```
//!
//! # Features
//!
//! - `thread_priority`: `SingletonThread::thread_setPriority()` through the `thread-priority` crate.
//! - `drop`: dropping a `SingletonThread` also waits for its thread to finish
//!   (without it, the drop only stops the loop and does not block).

#![allow(non_snake_case)]
#![allow(unused_parens)]

mod thread;
mod r#loop;

#[cfg(feature = "thread_priority")]
extern crate thread_priority;

use std::sync::Arc;
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};
use parking_lot::Mutex;
#[cfg(feature = "thread_priority")]
use thread_priority::{ThreadPriority, ThreadPriorityValue};
use crate::r#loop::{Loop, LoopState};
use crate::thread::Thread;

// compile and run the README example with the doc-tests
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

type MainFn = Box<dyn FnMut() + Send + 'static>;
type FilterFn = Box<dyn FnMut() -> bool + Send + 'static>;

/// Runs a user function on a thread, with at most one execution at a time.
///
/// See the crate documentation for examples.
pub struct SingletonThread
{
	_thread: Option<JoinHandle<()>>,
	_threadName: Option<String>,
	#[cfg(feature = "thread_priority")]
	_threadPriority: ThreadPriority,
	_threadFunc: Arc<Mutex<MainFn>>,
	// the Mutex only keeps SingletonThread `Sync`; it is accessed through `get_mut()`, never locked
	_filterPrefunc: Mutex<FilterFn>,
	_durationmin: Arc<Mutex<Duration>>,
	_loop: Arc<Mutex<LoopState>>,
}

impl SingletonThread
{
	/// create a new singletonThread
	pub fn new(mainFn: impl FnMut() + Send + 'static) -> Self
	{
		return Self::newFiltered(mainFn,||{true});
	}

	/// create a new singletonThread with a filter.
	/// the filter is called on each launch attempt, only when the thread is not running;
	/// it must return true if the thread can be launched, or false if not
	pub fn newFiltered(mainFn: impl FnMut() + Send + 'static, filterFn: impl FnMut() -> bool + Send + 'static) -> Self
	{
		return SingletonThread {
			_thread: None,
			_threadName: None,
			#[cfg(feature = "thread_priority")]
			_threadPriority: ThreadPriority::Crossplatform(ThreadPriorityValue::default()),
			_threadFunc: Arc::new(Mutex::new(Box::new(mainFn))),
			_filterPrefunc: Mutex::new(Box::new(filterFn)),
			_durationmin: Arc::new(Mutex::new(Duration::from_nanos(1))),
			_loop: Arc::new(Mutex::new(LoopState { mode: Loop::NO, running: false })),
		};
	}

	/// try to launch a new run: launched only if the thread is not running AND the filter returns true
	/// return if the thread has been launched
	pub fn thread_launch(&mut self) -> bool
	{
		return self.internal_thread_launch(false);
	}

	/// same as `thread_launch()`, but if the thread is running, mark the singleton to run one more time
	/// after the current run (does not stack: several calls during a run give one extra run).
	/// if the thread is not running and the filter refuses, nothing is marked.
	/// return if the thread has been launched immediately
	pub fn thread_launch_delayable(&mut self) -> bool
	{
		return self.internal_thread_launch(true);
	}

	/// minimum duration of a run, default 1ns: if the function ends earlier, the thread waits
	/// before looping or ending, so no new run can start before this duration
	pub fn duration_set(&mut self, duration: Duration)
	{
		*self._durationmin.lock() = duration;
	}

	/// minimum duration before another run can occur from frame per second (60 fps = 16.666 ms).
	/// 0 is treated as 1 fps (1 s)
	pub fn duration_setFPS(&mut self, fps: u32)
	{
		let durationnanos = 1_000_000_000/fps.max(1) as u64;
		*self._durationmin.lock() = Duration::from_nanos(durationnanos);
	}

	/// define if the thread runs the function again and again (it reuses the same thread).
	/// set to false to stop a looping thread after its current run (this also cancels a pending delayed run).
	pub fn loop_set(&mut self, canLoop: bool)
	{
		self._loop.lock().mode = canLoop.into();
	}

	/// set the name of the thread.
	/// the name is updated only if the thread launch is completely relaunched (no change when a loop ends)
	pub fn thread_setName(&mut self, name: impl Into<String>)
	{
		self._threadName = Some(name.into());
	}

	/// get the name of the thread
	pub fn thread_getName(&self) -> Option<&str>
	{
		return self._threadName.as_deref();
	}

	/// set the priority of the thread
	#[cfg(feature = "thread_priority")]
	pub fn thread_setPriority(&mut self, priority: ThreadPriority)
	{
		self._threadPriority = priority;
	}

	/// stop looping (cancelling a pending delayed run) and wait for the thread to finish.
	/// return `Err` if the user function panicked in that thread
	pub fn wait(&mut self) -> std::thread::Result<()> {
		self.loop_set(false);

		if let Some(threadinfo) = self._thread.take() {
			return threadinfo.join().map(|_| ());
		}

		return Ok(());
	}

	////// PRIVATE


	fn internal_thread_launch(&mut self,delayable: bool) -> bool
	{
		{
			let mut state = self._loop.lock();
			if (state.running)
			{
				// the thread checks `mode` under this lock before stopping: a delayed run set here is always seen
				if delayable && let Loop::NO = state.mode
				{
					state.mode = Loop::ONE;
				}
				return false;
			}
		}

		// not running: only this method (`&mut self`) can set `running` back to true
		if (!(self._filterPrefunc.get_mut())())
		{
			return false;
		}

		let arced = self._threadFunc.clone();
		let arcloop = self._loop.clone();
		let durationtowait = self._durationmin.clone();
		let spawnfunc = move ||
			{
				Self::InternalThreadFunc(arced, arcloop, durationtowait);
			};

		let mut innerthread = Thread::default();
		innerthread.name_set(self._threadName.clone());
		#[cfg(feature = "thread_priority")]
		{
			innerthread.priority_set(self._threadPriority);
		}

		self._loop.lock().running = true;
		match innerthread.build(spawnfunc)
		{
			Ok(spawned) => {
				// a previous thread may still be exiting: it will not run the function again, it is just detached
				self._thread = Some(spawned);
				return true;
			}
			Err(_) => {
				self._loop.lock().running = false;
				return false;
			}
		}
	}

	fn InternalThreadFunc(arced: Arc<Mutex<MainFn>>, arcloop: Arc<Mutex<LoopState>>, durationtowait: Arc<Mutex<Duration>>)
	{
		let _panicGuard = PanicGuard(arcloop.clone());
		loop
		{
			let instant = Instant::now();
			{
				let tmp = &mut arced.lock();
				tmp();
			}

			let timeelapsed = instant.elapsed();
			let durationtowait = *durationtowait.lock();
			if(timeelapsed<durationtowait)
			{
				sleep(durationtowait - timeelapsed);
			}

			let mut state = arcloop.lock();
			match state.mode
			{
				Loop::NO => {
					state.running = false;
					return;
				}
				Loop::ONE => {
					state.mode = Loop::NO;
				}
				Loop::YES => {}
			}
		}
	}
}

/// mark the thread as stopped if the user function panics, so the singleton can be relaunched
struct PanicGuard(Arc<Mutex<LoopState>>);

impl Drop for PanicGuard
{
	fn drop(&mut self) {
		if (std::thread::panicking())
		{
			self.0.lock().running = false;
		}
	}
}

/// when dropped, the thread stops looping (a pending delayed run is cancelled):
/// it ends after its current run.
/// with the feature "drop", the drop also waits for the thread to finish (ignoring wait error)
impl Drop for SingletonThread
{
	fn drop(&mut self) {
		#[cfg(feature = "drop")]
		{
			let _ = self.wait();
		}
		#[cfg(not(feature = "drop"))]
		{
			self.loop_set(false);
		}
	}
}

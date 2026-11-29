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
use crate::r#loop::Loop;
use crate::thread::Thread;

type MainFn = Box<dyn FnMut() + Send + 'static>;
type FilterFn = Box<dyn FnMut() -> bool + Send + 'static>;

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
	_loop: Arc<Mutex<Loop>>,
}

impl SingletonThread
{
	/// create a new singletonThread
	pub fn new(mainFn: impl FnMut() + Send + 'static) -> Self
	{
		return Self::newFiltered(mainFn,||{true});
	}

	/// create a new singletonThread with a filter.
	/// filter is run each time, after testing if the thread is running or not,
	/// filter must return true if the thread can be launched, or false if not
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
			_loop: Arc::new(Mutex::new(Loop::NO)),
		};
	}

	/// try to launch a new run, check if not running AND the filter function return true
	/// return if the thread have been launched
	pub fn thread_launch(&mut self) -> bool
	{
		return self.internal_thread_launch(false);
	}

	/// try to launch a new run, check if not running, AND the filter function returns true
	/// if it cannot be launched immediately, mark the class to run another time after the current one. can only mark one time.
	/// return if the thread have been launched immediately
	pub fn thread_launch_delayable(&mut self) -> bool
	{
		return self.internal_thread_launch(true);
	}

	/// minimum duration before another run can occur, default 1ns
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

	/// define if the thread auto relaunch himself (technically it just use the same thread)
	/// set to false if you want to stop a looped thread that running.
	pub fn loop_set(&mut self, canLoop: bool)
	{
		*self._loop.lock() = canLoop.into();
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

	/// set the thread to stop looping
	/// wait the thread is stopped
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
		let mut canLaunch = match &self._thread {
			None => true,
			Some(threadinfo) => {
				threadinfo.is_finished()
			}
		};

		if (canLaunch)
		{
			canLaunch = (self._filterPrefunc.get_mut())();
		}

		if (!canLaunch)
		{
			if(delayable)
			{
				let mut tmp = self._loop.lock();
				match *tmp
				{
					Loop::NO => {*tmp = Loop::ONE}
					_ => {}
				}
			}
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
		if let Ok(spawned) = innerthread.build(spawnfunc)
		{
			self._thread = Some(spawned);
			return true;
		}

		return false;
	}

	fn InternalThreadFunc(arced: Arc<Mutex<MainFn>>, arcloop: Arc<Mutex<Loop>>, durationtowait: Arc<Mutex<Duration>>)
	{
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

			let mut tmp = arcloop.lock();
			match *tmp
			{
				Loop::NO => {return;}
				Loop::ONE => {
					*tmp=Loop::NO;
				}
				Loop::YES => {}
			}
		}
	}
}

#[cfg(feature = "drop")]
/// when dropped, the thread is stopped and waited for completion
/// only if the feature "drop" is enabled
impl Drop for SingletonThread
{
	fn drop(&mut self) {
		let _ = self.wait();
	}
}

# SingletonThread

`SingletonThread` is a Rust library designed to manage the execution of a user-defined `FnMut` function on a 
thread following the **singleton pattern**. This ensures that at any given time, only **one instance of the thread** 
can be active. Before starting a new execution, the previous one must have completed.

This library offers functionality to control and limit thread execution frequency, 
making it ideal for scenarios where precise timing or controlled thread reuse is needed.

## Features

- **Singleton Thread Execution**: Ensures that only one thread instance runs at a time, via :
	- `thread_launch()`: Attempt to (re)launch the thread while ensuring that only a single thread instance is running. Returns `true` if it was launched.
	- `thread_launch_delayable()`: Same as `thread_launch()` but if the thread is already running, mark the singleton to run one additional time (do not stack).
- **Launch filter**: `newFiltered()` takes a second closure, called before each launch (only when the thread is not running); the launch happens only if it returns `true`.
- **Flexible Rerun Control**:
    - `duration_set()` or `duration_setFPS()`: Specify a minimum time interval between successive thread executions (default: 1 ns, can be changed dynamically).
    - `loop_set()`: Set the thread to continuously run the singleton (loop, can be changed dynamically)
    - `wait()`: Stop looping and wait for the thread to finish.
- **Thread settings**: `thread_setName()` / `thread_getName()`, and `thread_setPriority()` with the `thread_priority` feature.

Closures only need to be `FnMut + Send + 'static`; `SingletonThread` itself is `Send + Sync`.

## Getting Started

### Installation

```toml
[dependencies]
singletonThread = "3.0"
```

Upgrading from 2.x: see the migration notes in [CHANGELOG.md](CHANGELOG.md).

### features

* thread_priority : allow setting thread priority via `thread-priority` crate
* drop : when dropped, also wait for the thread to finish (blocking, ignore wait error)

When a `SingletonThread` is dropped, its thread always stops looping (a pending delayed run is cancelled) and ends after its current run.
Without the `drop` feature the drop does not block; with it, the drop waits for the thread to finish.

## Example Usage

To see the library in use, check out the test cases provided: [tests.rs](https://github.com/hyultis/singletonThread/blob/master/tests/tests.rs).

Below is a brief example showcasing the usage of the library:

```rust
use singletonThread::SingletonThread;

fn main() 
{ 
	let mut count = 0;
	let mut test_thread = SingletonThread::new(move || {
		count += 1;
		println!("Running my function in a thread! ({count})");
	});

	// Launch the thread.
	test_thread.thread_launch();

	// Wait for it to finish.
	test_thread.wait().unwrap();
}
```

## License

Licensed under either of the following:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))
- MIT license ([LICENSE-MIT](LICENSE-MIT) or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

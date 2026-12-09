"""Serial bounded native client. Timeout/cancel invalidates and terminates the session."""
import json
import math
import queue
import subprocess
import threading
import weakref


def _cleanup(process):
    if process.poll() is None:
        try:
            process.kill()
        except ProcessLookupError:
            pass
    process.wait()
    if process.stdin and not process.stdin.closed:
        try:
            process.stdin.close()
        except BrokenPipeError:
            pass


def _read_lines(stream, responses):
    try:
        while True:
            line = stream.readline(16 * 1024**2 + 1)
            if not line:
                break
            responses.put(line)
            if len(line) > 16 * 1024**2:
                break
    finally:
        stream.close()
        responses.put(None)


class QuerySession:
    def __init__(self, binary, budget=2*1024**3+32*1024**2, timeout=30):
        if not math.isfinite(timeout) or timeout <= 0:
            raise ValueError('timeout must be positive and finite')
        self.timeout = timeout
        self._closed = threading.Event()
        self._call_lock = threading.Lock()
        self._cleanup_lock = threading.Lock()
        self._responses = queue.Queue(maxsize=2)
        self.process = subprocess.Popen([str(binary), str(budget)], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE)
        self._finalizer = weakref.finalize(self, _cleanup, self.process)
        self._reader = threading.Thread(target=_read_lines,
                                       args=(self.process.stdout, self._responses), daemon=True)
        self._reader.start()

    def call(self, operation, timeout=None, **fields):
        if not self._call_lock.acquire(blocking=False):
            raise RuntimeError('concurrent calls on one session are forbidden')
        timer = None
        expired = threading.Event()
        try:
            if self._closed.is_set():
                raise RuntimeError('session closed or cancelled')
            deadline = self.timeout if timeout is None else timeout
            if not math.isfinite(deadline) or deadline <= 0:
                raise ValueError('timeout must be positive and finite')
            payload = json.dumps(dict(operation=operation, **fields)).encode()+b'\n'
            if len(payload) > 65536:
                raise ValueError('request exceeds 64KiB')
            def expire():
                expired.set()
                self.cancel()
            timer = threading.Timer(deadline, expire)
            timer.daemon = True
            timer.start()
            try:
                self.process.stdin.write(payload)
                self.process.stdin.flush()
                line = self._responses.get(timeout=deadline)
            except (OSError, ValueError, queue.Empty) as error:
                if expired.is_set() or isinstance(error, queue.Empty):
                    self.cancel()
                    raise TimeoutError('native query deadline exceeded; session terminated') from error
                self.cancel()
                raise RuntimeError('native reader exited or session cancelled') from error
            if expired.is_set():
                raise TimeoutError('native query deadline exceeded; session terminated')
            if self._closed.is_set():
                raise RuntimeError('session closed or cancelled; response discarded')
            if not line or len(line) > 16*1024**2:
                self.cancel()
                raise RuntimeError('reader exited or oversized response')
            try:
                response = json.loads(line)
            except (ValueError, TypeError) as error:
                self.cancel()
                raise RuntimeError('invalid native response') from error
            if not response['ok']:
                raise RuntimeError(response['error'])
            return response['result']
        finally:
            if timer:
                timer.cancel()
            self._call_lock.release()

    def cancel(self):
        self._closed.set()
        with self._cleanup_lock:
            self._finalizer()
            self.process.wait()

    def close(self):
        self.cancel()
        self._reader.join(timeout=1)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

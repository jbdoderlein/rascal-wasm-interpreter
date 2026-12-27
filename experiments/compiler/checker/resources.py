"""Run a command, and print its time and the largest memory of one of its processes."""
import resource, subprocess, sys, time

start = time.perf_counter()
status = subprocess.run(sys.argv[1:]).returncode
usage = resource.getrusage(resource.RUSAGE_CHILDREN)
print(f"{time.perf_counter() - start:.1f} s, processor {usage.ru_utime + usage.ru_stime:.1f} s, "
      f"{usage.ru_maxrss / 1e6:.2f} GB", file=sys.stderr)
sys.exit(status)

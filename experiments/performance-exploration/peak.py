import os,resource,subprocess,sys
p=subprocess.run(sys.argv[1:],capture_output=True,text=True)
print(*[l for l in p.stdout.splitlines() if ': ' in l and 'test' not in l], 'exit',p.returncode, 'peak', resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss//1024,'MB')

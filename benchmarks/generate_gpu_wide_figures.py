"""Regenerate the wide CUDA SVG figures; requires Matplotlib."""
from pathlib import Path
import csv
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

matplotlib.rcParams['svg.hashsalt'] = 'riverline-wide-20261212'

here = Path(__file__).resolve().parent
def read(name):
    with (here/'results'/f'gpu-wide-{name}-20261212.csv').open(newline='') as f:
        return list(csv.DictReader(f))

def save(fig, filename):
    path=here/'figures'/filename
    fig.savefig(path,metadata={'Date': None})
    path.write_text('\n'.join(line.rstrip() for line in path.read_text().splitlines())+'\n')
colors=['#2E755F','#416F9D','#BC7039','#91486D']
pot=20.0
curves=read('3bet-convergence')
fig, ax=plt.subplots(figsize=(8.0, 4.6),layout='constrained')
x=[int(r['round']) for r in curves]
for name,c,m in zip(['222','322','332','333'],colors,['o','s','D','^'],strict=True):
    y=[float(r[f'case_{name}_half_nashconv_cbb'])/pot for r in curves]
    ax.plot(x,y,label='/'.join(name),color=c,marker=m,markersize=5)
ax.axhline(.5,linestyle=':',color='#525b62',label='0.5% checkpoint target')
ax.set(xlabel='Alternating CFR+ rounds (both seats)',ylabel='Half-NashConv (% starting pot)',yscale='log',xticks=x)
ax.grid(axis='y',alpha=.24)
ax.legend(ncol=3,frameon=False)
save(fig,'gpu-wide-convergence-20261212.svg')
plt.close(fig)
fig, axes=plt.subplots(1,2,figsize=(9.0,3.7),layout='constrained')
menu=read('menu')
sizes=read('spr')
for ax,rows,k,div,unit,title in [
    (axes[0],menu[:4],'public_nodes',1e6,'Millions of public nodes','Changing the action menu'),
    (axes[1],sizes,'minimum_tile_explicit_bytes',2**30,'GiB of explicit CUDA buffers','Changing SPR at fixed ranges')]:
    labs=['/'.join(r['case']) for r in rows] if ax==axes[0] else [r['spr'] for r in rows]
    vals=[int(r[k])/div for r in rows]
    bars=ax.bar(labs,vals,color=colors[:len(rows)])
    if ax==axes[1]:
        for bar in bars[1:]:
            bar.set_facecolor('#FFFFFF'); bar.set_edgecolor('#416F9D');bar.set_hatch('///')
    ax.bar_label(bars,fmt='%.2f',padding=4)
    ax.set(title=title,ylabel=unit)
    ax.set_ylim(0,1.2*max(vals))
    ax.grid(axis='y',alpha=.18)
axes[0].set_xlabel('Bet sizes by street')
axes[1].set_xlabel('SPR (hatched = CPU layout projection)')
save(fig,'gpu-wide-capacity-20261212.svg')

"""Bounded least-squares fit for uncertain partition locations, never scale an entire drawing."""
import numpy as np


def fit(measure, controls, targets, *, grid=5., max_step=120., prior=0.075, iterations=10):
    """Fit dimensions only. Caller's measure() returns measured values, not multipliers.

    Each control is (initial, minimum, maximum). Targets include a weight used
    to prioritise dimensions visible on the drawing over indirect estimates.
    """
    if not controls or not targets or not 0<grid<=max_step or prior<=0 or not 1<=iterations<=50:
        raise ValueError('invalid calibration settings')
    base,lo,hi=np.asarray(list(controls.values()),dtype=float).T
    if not np.all(np.isfinite([base,lo,hi])) or np.any(lo>hi) or np.any(lo>base) or np.any(hi<base):
        raise ValueError('invalid partition bounds')
    keys=list(controls)
    raw,weights=np.asarray(list(targets.values()),dtype=float).T
    if not np.all(np.isfinite([raw,weights])) or np.any(weights<=0):
        raise ValueError('invalid reference')
    def score(pos):
        observed=measure(dict(zip(keys,map(float,pos))))
        actual=np.array([observed[k] for k in targets],dtype=float)
        if not np.all(np.isfinite(actual)):
            raise ValueError('non-finite measurement')
        return np.r_[(actual-raw)*weights,prior*(pos-base)/np.maximum(hi-lo,grid)]
    pos=base.copy()
    residual=score(pos)
    for _ in range(iterations):
        cols=[]
        for i in range(len(base)):
            probe=pos.copy()
            if hi[i]==lo[i]:
                cols.append(np.zeros_like(residual));continue
            delta=grid if hi[i]-pos[i]>=grid else -grid
            probe[i]=np.clip(probe[i]+delta,lo[i],hi[i])
            if probe[i]==pos[i]:probe[i]=hi[i]
            cols.append((score(probe)-residual)/(probe[i]-pos[i]))
        J=np.array(cols).T
        # Minimise the linearised error on the actual box. Cyclic exact
        # updates allow variables clamped on an early pass to move again.
        delta=np.zeros_like(pos)
        rhs=residual.copy()
        norms=np.sum(J*J,axis=0)
        lower=np.maximum(lo-pos,-max_step)
        upper=np.minimum(hi-pos,max_step)
        for sweep in range(500):
            change=0.
            for i,column in enumerate(J.T):
                if norms[i]<=1e-14:continue
                dx=min(upper[i]-delta[i],max(lower[i]-delta[i],-column@rhs/norms[i]))
                delta[i]+=dx
                rhs+=dx*column
                change=max(change,abs(dx))
            if change<.01:break
        for fraction in (1.,.5,.25,.125):
            trial=np.clip(np.round((pos+fraction*delta)/grid)*grid,lo,hi)
            if np.array_equal(trial,pos):continue
            res=score(trial)
            if res@res<residual@residual-1e-9:
                pos,residual=trial,res
                break
        else:break
    return dict(zip(keys,map(float,pos)))

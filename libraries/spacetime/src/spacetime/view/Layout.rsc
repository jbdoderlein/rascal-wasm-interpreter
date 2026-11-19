module spacetime::view::Layout

// Grid positions of the states, for the trace view

import List;
import Map;
import Set;
import util::Memo;

@synopsis{The groups of states sharing a column, with the column of each group.}
@description{
  `grp` maps a state to its group, `members` a group to its states, `col` a group to
  its column. `succ` holds the step constraints `<child, weight>` of every state.
}
private alias Columns = tuple[map[int,int] grp, map[int,set[int]] members, map[int,int] col,
                              map[int, set[tuple[int,int]]] succ];

@synopsis{Push columns right from the groups in `todo` until every step constraint holds again.}
@description{
  Columns only ever grow, starting from values that are below the longest path, so this
  ends on the longest path itself. It terminates because the constraints never form a
  cycle of positive weight: ((columnLayout)) refuses the merges that would.
}
private map[int,int] raise(Columns c, map[int,int] col, set[int] todo){
    while(todo != {}){
        int x = getOneFrom(todo);
        todo = todo - {x};
        for(int m <- c.members[x], <int n, int w> <- c.succ[m]){
            int y = c.grp[n];
            if(col[x] + w > col[y]){
                col[y] = col[x] + w;
                todo = todo + {y};
            }
        }
    }
    return col;
}

@synopsis{Whether a chain of steps of positive weight leads from group `from` to group `to`.}
@description{
  Such a chain needs `col(to) >= col(from) + 1`, so merging the two groups would ask a
  column to be greater than itself. A group on that chain is never to the right of `to`,
  which bounds the search.
}
private bool positiveChain(Columns c, int from, int to){
    set[tuple[int,bool]] seen = {};
    list[tuple[int,bool]] todo = [<from, false>];
    while(todo != []){
        int x = todo[-1][0];
        bool pos = todo[-1][1];
        todo = todo[..-1];
        for(int m <- c.members[x], <int n, int w> <- c.succ[m]){
            int y = c.grp[n];
            bool p = pos || w > 0;
            if(y == to && p){
                return true;
            }
            if(c.col[y] <= c.col[to] && <y, p> notin seen){
                seen = seen + {<y, p>};
                todo = todo + [<y, p>];
            }
        }
    }
    return false;
}

@synopsis{Column of every state: the longest path to it, with aligned states pulled onto the same column.}
@description{
  Columns are a layering problem, not something a single pass in id order can settle:
  an alignment constrains the two states it relates in *both* directions. When one
  migrated event replays as several, the replayed states form a chain that cannot fit
  in the single column of the event they came from, and the branch they replay has to
  be pushed right to make room for them.

  So the constraints are solved rather than assigned. Each step gives
  `col(child) >= col(parent) + 1`, except a branch migration, which is the same moment
  re-run and gives `col(child) >= col(parent)`. Each alignment asks for
  `col(new) == col(old)`, expressed by merging the two into one group. Longest-path
  layering over the resulting quotient graph then gives every group its column, and
  pushing a group right pushes everything after it, in either branch.

  An alignment is only honoured if it can be: merging states that a chain of steps
  already separates would need a column to be greater than itself. Those merges are
  dropped, lowest id first, so of several states aligned on one old state the first
  keeps the shared column and the rest follow their chain to the right.

  The columns are kept up to date as groups merge, rather than solved again for every
  candidate. They are the longest paths at every point, which settles most candidates
  at once: two groups on the same column cannot have a positive chain between them, and
  otherwise only a chain from the left one to the right one can be in the way.
}
map[int,int] columnLayout(Skeleton g, map[int,int] aligns, set[int] reach){
    map[int, set[tuple[int,int]]] succ = ( n: {} | int n <- reach );
    for(<int p, bool branch, int n> <- g, p in reach, n in reach){
        succ[p] = succ[p] + {<n, branch ? 0 : 1>};
    }
    Columns c = <( n: n | int n <- reach ), ( n: {n} | int n <- reach ), ( n: 0 | int n <- reach ), succ>;
    // Longest paths before any merge: a step always goes from a lower id to a higher one
    // (see laneLayout), so one pass in id order settles every column.
    for(int n <- sort(toList(reach)), <int m, int w> <- succ[n]){
        if(c.col[n] + w > c.col[m]){
            c.col[m] = c.col[n] + w;
        }
    }
    // should there be a step to a lower id, raise fixes what the pass left wrong
    c.col = raise(c, c.col, { n | int n <- reach, <int m, int w> <- succ[n], c.col[n] + w > c.col[m] });

    for(int n <- sort(toList(reach)), n in aligns, int a := aligns[n], a in reach){
        int rn = c.grp[n];
        int ra = c.grp[a];
        if(rn == ra){
            continue;
        }
        int left = c.col[rn] <= c.col[ra] ? rn : ra;
        int right = left == rn ? ra : rn;
        if(c.col[left] < c.col[right] && positiveChain(c, left, right)){
            continue;
        }
        // the larger group absorbs the smaller one
        int keep = size(c.members[rn]) >= size(c.members[ra]) ? rn : ra;
        int gone = keep == rn ? ra : rn;
        for(int m <- c.members[gone]){
            c.grp[m] = keep;
        }
        c.members[keep] = c.members[keep] + c.members[gone];
        c.members = delete(c.members, gone);
        c.col[keep] = c.col[right];
        c.col = raise(c, c.col, {keep});
    }

    return ( n: c.col[c.grp[n]] | int n <- reach );
}

@synopsis{Lane layout: time runs left to right, every branch gets its own row.}
@description{
  Column: see ((columnLayout)).

  Lane: the first interaction child of a state continues its parent's lane. A branch
  migration or state edit, and any further child, opens a new lane below all the
  existing ones. Ids grow over time, so a single pass in id order always meets a
  parent before the states that hang off it.
}
map[int, tuple[int col, int lane]] laneLayout(set[int] nodes, Skeleton g, map[int,int] aligns){
    map[int,int] lane = (0: 0);
    set[int] continued = {};   // states whose lane a child already continues
    int nextLane = 1;
    rel[int to, int from, bool branch] parents = { <n, p, b> | <int p, bool b, int n> <- g };
    for(int n <- sort(nodes), n != 0){
        for(<int p, bool branch> <- parents[n], p in lane){
            int l = lane[p];
            if(branch || p in continued){
                l = nextLane;
                nextLane = nextLane + 1;
            } else {
                continued = continued + {p};
            }
            lane[n] = l;
        }
    }
    map[int,int] col = columnLayout(g, aligns, domain(lane));
    return ( n: <col[n], lane[n]> | int n <- lane );
}

@synopsis{The trace's shape: its steps, and whether each one is a branch edge.}
alias Skeleton = rel[int from, bool branch, int to];

@synopsis{Grid positions of the states of a trace (and of its draft, laid out together).}
@description{
  The draft's ids come after the committed ones, so it ends up in the bottom lanes.
  Memoized on the shape only, so a re-render (e.g. on a selection) does not lay out again.
}
@memo=maximumSize(16)
rel[str,int,int] skeletonPositions(set[int] nodes, Skeleton g, map[int,int] aligns){
    map[int, tuple[int col, int lane]] pos = laneLayout(nodes, g, aligns);
    return { <"<i>", pos[i].col, pos[i].lane> | int i <- pos };
}


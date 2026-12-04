TODO: inline the snapshots input to the expected output so that we don't need to switch between files, easier navigation.
# sequence
## single event
A --> B: c
A ..> B: c
A --- B: c
A ... B: c
A --> B: cccc
A <-- B: c
A <-- B: cccc
AA --> B: c
AAA --> B: c
A --> BB: c
A --> BBB: c
AA --> BB: c

## multi event
A --> B: c1
A --> B: c2

A --> B: c
A --> B: cccc

## 3 actor
A --> B: c
B --> C: c

A --> B: c
A --> C: c

A --> B: c
A <-- C: c

A --> B: c
A --> C: cccc

A --> B: c
A <-- C: cccc

# pseudo code
- parse
```
Actor { name: String }
Event { from: usize, to: usize, message: String }
Arrow { body: Body, head: Head}
Vec<Actor>
Vec<Event>
Vec<Arrow>
```

- draw:
  - draw rectangle:
```
paddings = vec::new()
paddings = calculate consecutive padding based on the neighboring actor name length and the maximum event message length between neighboring actors.
for (a, p) in (actors, paddings) {
  draw_rect(a, p);
}
```
  - draw horizontal:
```
from and to decide where to put the event message
reuse paddings to calculate the whitespace between non message or messaged columns
from and to can also decide where to put the arrow head
```

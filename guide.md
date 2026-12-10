# The Plain Guide

Plain is a programming language invented by Mohammad Shadab. Its code reads like English. This guide covers everything in version 0.2.

**Contents**

1. [Basics](#1-basics)
2. [Values](#2-values)
3. [Math and comparisons](#3-math-and-comparisons)
4. [Decisions](#4-decisions)
5. [Loops](#5-loops)
6. [Lists](#6-lists)
7. [Things (maps)](#7-things-maps)
8. [Your own commands](#8-your-own-commands)
9. [Errors](#9-errors)
10. [Files and input](#10-files-and-input)
11. [Built-in functions](#11-built-in-functions)
12. [Apps](#12-apps)
13. [Games](#13-games)
14. [Physics](#14-physics)
15. [3D](#15-3d)
16. [Web requests](#16-web-requests)
17. [Web servers](#17-web-servers)
18. [Database](#18-database)
19. [Other files and packages](#19-other-files-and-packages)
20. [Sharing your program](#20-sharing-your-program)
21. [Editor support](#21-editor-support)
22. [Colors](#22-colors)
23. [Quick reference](#23-quick-reference)

---

## 1. Basics

- One command per line. Each line starts with a command word: `set`, `say`, `if`, `repeat` and so on.
- Blocks (the inside of an `if`, a loop or a command) close with `end`. Indentation is only for looks.
- Comments start with `#`.
- `the` is optional everywhere. `if the left key is held` and `if left key is held` mean the same thing.
- Names are not case sensitive, and they can't contain spaces. Use underscores: `new_task`, `high_score`.

```
# This is a comment
set name to "Shadab"
say "Hello, {name}!"
```

## 2. Values

| Kind | Examples |
|---|---|
| Number | `42`, `3.14`, `-7`, `1_000_000` |
| Text | `"hello"`, `"Score: {score}"` |
| Yes/no | `yes`, `no` (also `true`, `false`, `on`, `off`) |
| Nothing | `nothing` |
| List | `[1, 2, 3]`, `["a", "b"]`, `an empty list` |
| Thing (map) | `{name: "Sam", age: 30}` |

**Setting values:**

```
set score to 0
set player_name to "Ava"
let lives = 3          # also works
remember tasks as []   # sets it only if it doesn't exist yet
```

**Text** can include values inside `{ }`:

```
say "You have {lives} lives and {count of tasks} tasks"
say "Next year you'll be {age + 1}"
```

Use `\n` for a new line and `\{` for a real curly brace.

## 3. Math and comparisons

Symbols and words both work:

| Symbols | Words |
|---|---|
| `a + b` | `a plus b` |
| `a - b` | `a minus b` |
| `a * b` | `a times b` |
| `a / b` | `a divided by b` |
| `a % b` | `a mod b` |
| | `a to the power of b` |

**Changing a value in place:**

```
add 5 to score
subtract 1 from lives
multiply price by 2
divide total by 4
increase speed by 10
decrease fuel by 0.5
```

**Comparisons:**

```
if score is 100 then ...
if score is not 0 then ...
if age is greater than 17 then ...
if age is less than 13 then ...
if age is at least 18 then ...
if age is at most 12 then ...
if temp is between 20 and 30 then ...
if name is empty then ...
if number is even then ...
if number is odd then ...
if answer is nothing then ...
if value is a number then ...      # number, text, list, map, sprite
if fruits contains "mango" then ...
if "mango" is in fruits then ...
if name starts with "S" then ...
if file_name ends with ".png" then ...
```

`>`, `<`, `>=`, `<=`, `==` and `!=` work too. Combine conditions with `and`, `or` and `not`.

## 4. Decisions

```
if score is greater than 100 then
  say "Amazing!"
otherwise if score is greater than 50 then
  say "Good job"
otherwise
  say "Keep going"
end
```

Short form on one line:

```
if lives is 0 then say "Game over"
if door_open then say "Come in" otherwise say "Knock first"
```

## 5. Loops

```
repeat 3 times
  say "Hip hip hooray!"
end

repeat while fuel is greater than 0
  subtract 1 from fuel
end

repeat until done
  ...
end

repeat forever
  ...
  if finished then stop
end

for each fruit in fruits
  say fruit
end

for each n from 1 to 10
  say n
end

for each n from 10 to 0 by -2
  say n
end

for each fruit and position in fruits     # position starts at 1
  say "{position}. {fruit}"
end

for each key and value in scores           # going through a thing
  say "{key}: {value}"
end
```

`stop` leaves a loop. `skip` jumps to the next round.

## 6. Lists

Positions start at **1**.

```
make a list called fruits with "apple", "mango"
set numbers to [5, 3, 9]
set empty_one to an empty list

add "banana" to fruits              # add to the end
insert "kiwi" into fruits at 1      # add at a position
remove "apple" from fruits          # remove by value
clear fruits                        # remove everything

say item 2 of fruits
say fruits[1]
say first of fruits
say last of fruits
say count of fruits
set fruits[1] to "lemon"

sort fruits
sort fruits descending
sort people by age
reverse fruits
shuffle fruits

say random item from fruits
say fruits contains "mango"
say position(fruits, "mango")
say slice(fruits, 2, 3)
say join fruits with ", "
```

**Working with every item at once** uses small functions written `fn x => ...`:

```
set big to filter(numbers, fn n => n > 4)
set doubled to transform(numbers, fn n => n * 2)
set first_big to find(numbers, fn n => n > 4)
say any(numbers, fn n => n > 8)
say all(numbers, fn n => n > 0)
say reduce(numbers, fn total, n => total + n, 0)
set by_length to sort_by(words, fn w => length of w)
```

## 7. Things (maps)

A thing groups named values together.

```
make a thing called rocket with name "Falcon", fuel 100, crew 4
set player to {name: "Ava", score: 0}

say rocket's name
say rocket.fuel                   # also works
set rocket's fuel to 80
subtract 10 from rocket's fuel
set rocket's speed to 7000        # adds a new property

say keys of rocket
say values of rocket
say rocket contains "fuel"
remove "crew" from rocket
```

Lists and things are shared, not copied. If two names point to the same list, changing it through one name changes it for both. Use `copy(x)` to make a separate copy.

## 8. Your own commands

Define a command with `to`. It can take inputs and give back a result.

```
to greet someone
  say "Welcome, {someone}!"
end

to area width and height
  give back width * height
end

to double n
  give back n * 2
end

greet "Arif"
say area(4, 5)
say area 4, 5
set a to double of 7        # 'of' works for commands with one input
```

Inside a command, new names stay inside it. Names that already exist outside (like `score`) are shared, so commands can update your game or app.

Commands can call themselves:

```
to factorial n
  if n is at most 1 then give back 1
  give back n * factorial(n - 1)
end
```

## 9. Errors

Plain explains problems in plain words and shows the line. You can also catch errors yourself:

```
try
  read file "settings.txt" into settings
if it fails
  say "No settings yet: {error}"
  set settings to ""
end
```

Raise your own error with `fail`:

```
if amount is less than 0 then fail with "The amount can't be negative"
```

## 10. Files and input

```
write "Hello" to file "notes.txt"         # create or replace
append "Another line" to file "notes.txt"  # add a new line at the end
read file "notes.txt" into notes
say lines of notes
if exists("notes.txt") then say "Found it"
delete file "notes.txt"

write scores to file "scores.json"         # lists and things are saved as JSON
read file "scores.json" into text_data
set scores to from_json(text_data)

ask "What's your name?" and store it in name
wait 2 seconds
wait 500 milliseconds
```

File paths are relative to the program's folder.

## 11. Built-in functions

Call them with `of` for one input, or with brackets for any number: `length of name`, `round(3.14159, 2)`.

| Area | Functions |
|---|---|
| Counting | `length`, `count`, `size` |
| Lists | `first`, `last`, `sum`, `average`, `max`, `min`, `sorted`, `reversed`, `unique`, `range`, `slice`, `position`, `join`, `copy` |
| List helpers | `filter`, `transform`, `find`, `any`, `all`, `reduce`, `sort_by` |
| Text | `uppercase`, `lowercase`, `trim`, `split`, `words`, `lines`, `characters`, `replace`, `repeat_text` |
| Converting | `text`, `number`, `type`, `json`, `from_json`, `x as text`, `x as number` |
| Math | `round`, `floor`, `ceiling`, `abs`, `sqrt`, `squared`, `cube`, `power`, `log`, `sin`, `cos`, `tan`, `atan2`, `clamp` |
| Random | `random number from 1 to 6`, `random item from list`, `random` (0 to 1) |
| Time | `time` (seconds since start), `now` (timestamp), `date` (today, like 2026-12-10) |
| System | `exists(path)`, `env(name)` |

Angles in `sin`, `cos` and `tan` are in degrees.

## 12. Apps

Start with `use ui`. An app is made of **screens**. Everything on a screen is redrawn many times a second, so when your data changes, the screen shows it right away. You never refresh anything yourself.

```
use ui
make a window "Counter" sized 400 by 300
remember count as 0

screen "Counter"
  title "Count: {count}"
  row
    button "+1" colored green when clicked add 1 to count
    button "Reset" when clicked set count to 0
  end
end

start the app
```

Put app data in `remember` at the top, outside the screens.

**Widgets:**

```
title "Big heading"
heading "Smaller heading"
subtitle "Even smaller"
text "Normal text"
text "Note" in gray, small, italic
text "Warning" colored red, bold, size 20

button "Save" when clicked
  ...
end
button "Delete" colored red, small when clicked remove item from items

text field bound to name, placeholder "Your name", width 300
text field bound to search when submitted run_search
text area bound to notes
checkbox "Remember me" bound to remember_me
checkbox bound to task's done
toggle "Dark mode" bound to dark_mode
slider "Volume" from 0 to 100 bound to volume
dropdown "Size" from ["Small", "Medium", "Large"] bound to size
progress bar 0.7
image "logo.png" sized 120 by 120
link "Open website" to "https://example.com"
divider
spacer
spacer 30
```

`bound to` connects a widget to a value in both directions. Typing in a text field changes the value, and changing the value in code changes the text field.

**Layout:**

```
row          # side by side
  ...
end
column       # top to bottom
  ...
end
card         # a rounded box
  ...
end
scroll       # a scrolling area
  ...
end
```

**Lists on screen.** Use a normal `for each`:

```
for each task in tasks
  card
    text task's name
  end
end
```

**Several screens.** With more than one screen, Plain adds tabs at the bottom:

```
screen "Home" with icon "home"
  ...
end
screen "Settings" with icon "gear"
  ...
end
```

Icons: `home`, `list`, `gear`, `star`, `heart`, `user`, `search`, `plus`, `chart`, `music`, `chat`, `calendar`, `info`, `check`.

Switch screens in code with `go to screen "Settings"`.

**Other app commands:**

```
theme dark
theme light
background is light gray
show message "Saved!"        # a pop-up with an OK button
every 1 second ... end       # timers work in apps too
stop program                 # close the app
```

## 13. Games

Start with `use game`. A game sets things up, then runs `every frame` blocks about 60 times a second.

```
use game
make a window "My Game" sized 800 by 600
background is black
...
start the game
```

`start the game` must be the last line.

**Sprites** are the things in your game. A sprite is a thing with `x`, `y`, `width`, `height`, `rotation`, `color`, `visible`, `layer` and `opacity`, and you can add your own properties too.

```
make a sprite called hero as a box sized 40 by 40 colored blue at 100, 200
make a sprite called ball as a circle sized 20 by 20 colored white at 400, 300

load image "ship.png" as ship_picture
make a sprite called ship from ship_picture at 400, 300

make a sprite as a circle sized 10 by 10 colored yellow at 50, 50
add it to bullets            # 'it' is the last thing you made
```

A sprite is drawn while your program can still reach it, through a name, a list or a thing. Remove it from its list and it disappears. To hide one, use `set hero's visible to no`.

Sprites also have `left`, `right`, `top`, `bottom`, `center_x` and `center_y`.

**Moving:**

```
move hero left by 5
move hero right by 300 per second     # smooth, frame-rate independent
move hero up by 10
move hero down by 10
move ship forward by 200 per second   # in the direction it faces
move hero to 100, 200
turn ship left by 180 per second
turn ship right by 90
turn ship to 45 degrees
keep hero inside window
```

**Input:**

```
if left key is held then ...
if space key is pressed then ...      # only the moment it goes down
if a key is released then ...
if key "w" is held then ...
if mouse is pressed then ...
say mouse x, mouse y

when space key is pressed
  shoot
end

when mouse is clicked
  ...
end
```

Keys: `left`, `right`, `up`, `down`, `space`, `enter`, `escape`, `tab`, `shift`, `a` to `z` and `0` to `9`.

**Collisions and the screen:**

```
if hero touches coin then ...
if hero touches enemies then ...      # works with a whole list
if rock is below window then ...
if rock is above window then ...
if bullet is off screen then ...
say distance(hero, enemy)
say angle(hero, enemy)
say window width, window height
```

**Timers:**

```
every frame
  ...
end

every 2 seconds
  spawn_enemy
end

every 500 milliseconds
  ...
end
```

**Drawing** (use it inside `every frame`):

```
draw text "Score: {score}" at 20, 20 size 28 white
draw box at 10, 10 sized 200 by 20 colored dark gray
draw box at 10, 10 sized 200 by 20 colored white outline
draw circle at 400, 300 radius 50 colored red
draw line from 0, 0 to 800, 600 colored green thickness 3
draw image ship_picture at 100, 100 sized 64 by 64
```

**Sound and effects:**

```
load sound "boom.wav" as boom
play boom
play music_track looping
stop all sounds
shake screen
show message "Level complete!"
hide message
stop game          # freeze the game (key presses still work)
resume game        # continue
stop program       # close the window
```

Sounds can be `.wav` or `.ogg`.

## 14. Physics

Plain moves things for you when you give them gravity or a speed.

```
make hero fall          # gravity pulls it down
make ground solid       # things land on it and can't pass through
make ball bouncy        # bounces when it lands
make hero float         # no more gravity
make hero still         # stop moving
```

Every sprite can have a speed in pixels per second: `vx` (sideways) and `vy` (up and down, where minus is up). Plain moves anything that has a speed, and stops it at solid things.

```
set hero's vx to 250                        # run right
if hero's on_ground then set hero's vy to -600    # jump
```

`on_ground` is yes while the sprite stands on something solid. Change the pull with `set gravity to 2000`. See `examples/jumper.plain` for a full platformer.

## 15. 3D

Add `use 3d` and make 3D objects. Positions are `x, y, z`, where `y` is up.

```
use game
use 3d

make a window "My World" sized 900 by 600
background is light sky

make a plane called ground sized 50 by 50 colored dark green at 0, 0, 0
make a cube called box sized 1 colored orange at 0, 3, 0
make a cube called wall sized 6 by 2 by 0.5 colored gray at 0, 1, 8   # width by height by depth
make a sphere called ball sized 1.5 colored sky at 2, 5, 2
make a cylinder called post sized 0.4 by 2 colored brown at -3, 1, 0
make a pyramid called roof sized 2 colored gold at 4, 1, 4

load model "rocket.obj" as rocket_model
make a model called rocket from rocket_model sized 3 at 0, 1.5, -4

start the game
```

**Moving in 3D:**

```
move car forward by 10 per second     # the way it faces
move car left by 2
move car up by 1
turn car left by 90 per second
move car to 0, 0.5, 0
set box's rotation to 45      # turning around the up axis
set box's pitch to 20         # tipping forward
set box's roll to 10          # tipping sideways
```

**The camera:**

```
put camera at 0, 8, -15 looking at 0, 0, 0
point camera at 5, 0, 5
make camera follow car                      # stays behind it
make camera follow car from 0, 6, -12       # choose the distance
```

Like sprites, a 3D object is drawn while your program can reach it through a name, a list or a thing. Physics works in 3D too: `make box fall`, `make ball bouncy`. Planes are solid on their own. `touches` works between 3D objects. Models are `.obj` files, which most 3D tools can export.

## 16. Web requests

`fetch` gets data from a web address. JSON answers turn into lists and things you can use right away.

```
set repo to fetch "https://api.github.com/repos/Imshad18/plain"
say "{repo's name} has {repo's stargazers_count} stars"

set reply to post("https://example.com/api/orders", {item: "Tea", quantity: 2})
set data to fetch("https://example.com/api", {method: "PUT", body: {done: yes}, headers: {Authorization: "Bearer abc"}})
download("https://example.com/logo.png", "logo.png")
say url_encode("hello world")
```

If the server answers with an error, `fetch` fails. Catch it with `try ... if it fails ... end`.

## 17. Web servers

Answer web requests with `when someone visits`, then start the server.

```
use web

when someone visits "/"
  reply with "<h1>Hello from Plain</h1>"
end

when someone visits "/hello/{name}"
  reply with {message: "Hello, {request's name}!"}
end

when someone sends to "/orders"
  set order to request's body
  if order's quantity is less than 1 then reply with error "Quantity must be at least 1"
  reply with {ok: yes}
end

serve files from "public"
start the server on port 8080
```

- `when someone visits` answers GET requests. `sends to` answers POST, `updates` answers PUT, `deletes` answers DELETE, and `requests` answers any of them.
- Parts of the path in `{ }` become part of `request`: `request's name`.
- `request` also has `method`, `path`, `query` (the part after `?`), `body` (JSON is turned into things) and `headers`.
- `reply with` sends text, HTML, or a thing or list as JSON. Add `as html`, `as text` or `status 201` if you want.
- `reply with error "..."` sends `{"error": "..."}` with status 400. Add `status 404` to change it.
- `reply with file "page.html"` sends a file.
- `serve files from "public"` shares a whole folder, like a website.

See `examples/shop_server.plain` for a full API with a database.

## 18. Database

Plain keeps tables of things in one file, so you don't have to set anything up.

```
use database
open database "shop.db" as db

save {name: "Tea", price: 3} into db table "products"
set products to everything in db table "products"
say count of everything in db table "products"

set tea to find_by_id(db, "products", 1)
set tea's price to 4
save tea into db table "products"            # it has an id now, so this updates it

remove tea from db table "products"
remove everything from db table "products"

set cheap to filter(everything in db table "products", fn p => p's price < 5)
```

Every saved thing gets an `id`. For full control you can run SQL: `sql(db, "SELECT * FROM t_products")`. Use `open database as db` (with no file name) for a database that only lives while the program runs.

## 19. Other files and packages

Split big programs into files and bring them in with `use`:

```
use "helpers.plain"         # a file next to your program
use "levels/level1.plain"
```

Everything the file defines (commands and values) becomes available, and you can call its commands like built-in ones.

**Packages** are Plain files shared on GitHub. A package is a GitHub repository with a `main.plain` file.

```
use "someone/colors"
```

Plain downloads it into a `plain_packages` folder the first time. You can also install one yourself with `plain install someone/colors`. If a package needs more files, list them in a `plain.json` file: `{"files": ["sprites/hero.png"]}`.

## 20. Sharing your program

`plain build` turns your program, and everything in its folder, into one program that runs without Plain installed:

```
plain build game.plain                  # for the computer you're on
plain build game.plain --for windows    # game.exe
plain build game.plain --for mac
plain build game.plain --for linux
plain build game.plain --name "Space Dodge"
```

The result goes in a `dist` folder. Building for another kind of computer downloads that computer's Plain runtime from the latest Plain release.

**For the web.** `plain build game.plain --for web` makes a folder (`dist/game-web`) with your game inside a web page. Try it with `plain serve dist/game-web`, then open `http://localhost:8000`. To share it, upload the whole folder to any web host, such as GitHub Pages, itch.io or Netlify. Games and text programs run in the browser. Apps with screens, web servers, databases and web requests need the desktop version for now.

**For Android.** The Plain player for Android is built by GitHub (see the `android` job in `.github/workflows/build.yml`). It runs the program in `android_assets/program.pack`. To make one for your game, pack it with `python3 tools/pack.py game.plain android_assets/program.pack` and run the same build. Taps count as mouse clicks, so use `when mouse is clicked` and `mouse x` for touch controls.

**Online.** The Plain website has a playground where anyone can write and run Plain in the browser and share a link to their program.

## 21. Editor support

- `plain check game.plain` finds problems without running the program.
- `plain lsp` is a language server. Any editor that speaks the Language Server Protocol (VS Code, Neovim, Helix, Zed, Sublime) can use it for problems, completion and hover help.
- The VS Code extension in `editors/vscode` adds colors, problems as you type, completion, hover help and a run button. Each release includes it as `plain-vscode.vsix`. In VS Code, choose **Extensions → … → Install from VSIX**.

## 22. Colors

Color names: `white`, `black`, `red`, `green`, `blue`, `yellow`, `orange`, `purple`, `pink`, `gray`, `brown`, `cyan`, `magenta`, `teal`, `gold`, `silver`, `navy`, `lime`, `maroon`, `violet`, `sky`, `transparent`.

Add `light` or `dark` in front of any of them: `light blue`, `dark green`.

You can also use hex codes like `"#ff8800"`, or a list of red, green and blue from 0 to 255 like `[255, 136, 0]`.

## 23. Quick reference

| Do this | Write this |
|---|---|
| Store a value | `set x to 5` |
| Show something | `say x` |
| Change a number | `add 1 to x`, `subtract 1 from x` |
| Decide | `if ... then ... otherwise ... end` |
| Repeat | `repeat 5 times ... end`, `for each x in list ... end` |
| Make a list | `make a list called names with "a", "b"` |
| Make a thing | `make a thing called car with speed 0` |
| Make a command | `to name inputs ... give back result end` |
| Catch errors | `try ... if it fails ... end` |
| Ask the user | `ask "Name?" and store it in name` |
| Files | `write x to file "f.txt"`, `read file "f.txt" into x` |
| App | `use ui`, `screen "Home" ... end`, `start the app` |
| Game | `use game`, `every frame ... end`, `start the game` |
| Physics | `make hero fall`, `make ground solid`, `set hero's vx to 200` |
| 3D | `use 3d`, `make a cube called box at 0, 1, 0`, `make camera follow box` |
| Web data | `set data to fetch "https://..."` |
| Web server | `when someone visits "/" ... reply with ... end`, `start the server` |
| Database | `open database "app.db" as db`, `save x into db table "t"` |
| Other files | `use "helpers.plain"`, `use "owner/package"` |
| Share | `plain build game.plain` |

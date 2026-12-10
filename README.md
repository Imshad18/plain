# Plain

**A programming language you can read like English.**

Invented by **Mohammad Shadab**.

Plain is a scripting language for building real things: desktop apps with buttons and screens, 2D games with sprites and sound, and everyday programs that work with files and data. Code reads like plain English, and when something goes wrong, Plain tells you what happened in plain English too.

```
make a list called fruits with "apple", "mango", "banana"
add "grape" to fruits

for each fruit in fruits
  if fruit starts with "m" then say "{fruit} is my favourite"
end
```

| Games | Apps |
|---|---|
| ![Space Dodge](docs/images/space_dodge.png) | ![Todo app](docs/images/todo_app.png) |
| ![Asteroids](docs/images/asteroids.png) | ![Todo app, dark mode](docs/images/todo_app_dark.png) |

Each screenshot comes from one of the programs in [`examples/`](examples).

---

## Why Plain

- **Reads like English.** `add 1 to score`, `if rock touches player then ...`, `remember tasks as an empty list`.
- **Apps with real UI.** Screens, tabs, buttons, text fields, checkboxes, toggles, sliders, cards and dark mode. Change a value and the screen updates by itself.
- **Games built in.** Windows, sprites, images, keyboard and mouse, collisions, sound, screen shake and a game loop, with no setup.
- **Friendly errors.** Plain shows the line, explains what went wrong and suggests a fix.

  ```
  Problem on line 2 of game.plain
       2 | add 1 to scroe
    I don't know what 'scroe' is yet. Set it first, like: set scroe to 0. Did you mean 'score'?
  ```
- **One small program.** Plain is written in Rust and ships as a single file of about 10 MB. You don't need to install anything else.

---

## A game in 40 lines

```
use game

make a window "Space Dodge" sized 800 by 600
background is dark navy

make a sprite called player as a box sized 50 by 30 colored sky at 375, 540
remember rocks as an empty list
remember score as 0
remember speed as 200

every 0.6 seconds
  make a sprite as a circle sized 40 by 40 colored orange at random number from 0 to 760, -50
  add it to rocks
end

every frame
  if left key is held then move player left by 380 per second
  if right key is held then move player right by 380 per second
  keep player inside window

  for each rock in rocks
    move rock down by speed per second
    if rock touches player then
      shake screen
      show message "Game over! Score: {score}"
      stop game
    end
    if rock is below window then
      remove rock from rocks
      add 1 to score
    end
  end

  increase speed by 6 per second
  draw text "Score: {score}" at 20, 16 size 30 white
end

start the game
```

## An app in 30 lines

```
use ui

make a window "My Tasks" sized 460 by 640
remember tasks as an empty list
remember new_task as ""

to add_task
  if new_task is not empty then
    add {name: new_task, done: no} to tasks
    set new_task to ""
  end
end

screen "Tasks"
  title "My Tasks"
  row
    text field bound to new_task, placeholder "What needs doing?" when submitted add_task
    button "Add" colored blue when clicked add_task
  end

  for each task in tasks
    card
      row
        checkbox bound to task's done
        text task's name, crossed out when task's done
        button "Delete" colored red, small when clicked remove task from tasks
      end
    end
  end
end

start the app
```

---

## Install

### Build from source

You need [Rust](https://rustup.rs).

```
git clone https://github.com/Imshad18/plain
cd plain
cargo build --release
```

The `plain` program will be in `target/release/`. Copy it somewhere on your PATH.

On Linux, install the sound library first:

```
sudo apt install libasound2-dev
```

## Use

```
plain run game.plain     run a program
plain game.plain         same thing
plain                    open the interactive prompt
plain new hello          create a starter program
plain help               show help
```

---

## Learn

- **[The Plain Guide](docs/GUIDE.md)** covers the whole language: values, lists, things, commands, loops, errors, files, apps and games.
- **[Examples](examples)**:
  - `tour.plain`: a quick tour of the language
  - `guess_the_number.plain`: a terminal game
  - `space_dodge.plain`: a 2D arcade game made from shapes
  - `asteroids.plain`: a game with images, rotation, shooting and sound
  - `todo_app.plain`: a two-screen app with dark mode
  - `notes_app.plain`: a notes app that saves to a file

---

## Roadmap

Plain is at version 0.1. Next up:

- [ ] Web requests and JSON APIs (`fetch`)
- [ ] Web servers (`when someone visits "/products"`)
- [ ] A built-in database
- [ ] Packages (`use "someone/package"`)
- [ ] 3D scenes and physics
- [ ] Exporting apps and games as standalone programs, then phone builds
- [ ] Editor support: syntax highlighting and a language server
- [ ] A faster bytecode engine

## License

MIT. See [LICENSE](LICENSE).

Plain was invented and is maintained by Mohammad Shadab ([@Imshad18](https://github.com/Imshad18)).

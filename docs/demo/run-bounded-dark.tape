Output docs/demo/run-bounded-dark.gif
Set Theme "Catppuccin Mocha"
Set Shell bash
Set FontSize 16
Set Width 1200
Set Height 300
Set WindowBar Colorful
Set TypingSpeed 45ms
Hide
Set TypingSpeed 0
Sleep 500ms
Type `export PS1='$ ' PATH="$PWD/target/release:$PATH"`
Enter
Sleep 500ms
Type "clear"
Enter
Sleep 600ms
Show
Set TypingSpeed 45ms
Type "run-bounded --timeout 3 -- sh -c 'echo started; sleep 60'"
Enter
Sleep 4500ms
Type "echo $?"
Enter
Sleep 2500ms

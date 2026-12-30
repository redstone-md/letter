#!/usr/bin/env bash
# Tries what makes the window empty on Ubuntu 22.04.
look() {
    name=$1; shift
    env "$@" /usr/bin/letter --demo >"pictures/$name.log" 2>&1 &
    letter=$!
    for wait in 5 10 20; do
        sleep "$wait"
        import -window root "pictures/$name-$wait.png"
        echo "$name after +$wait s: $(convert "pictures/$name-$wait.png" -format %k info:) colours"
    done
    id=$(xdotool search --onlyvisible --name '^Letter' | head -1)
    xwd -silent -id "$id" | convert xwd:- "pictures/$name-window.png"
    echo "$name window: $(convert "pictures/$name-window.png" -format %k info:) colours"
    top -b -n1 -p $letter | tail -1
    xwininfo -id "$id" | grep -E 'Depth|Map|geometry'
    xdotool mousemove 500 400; sleep 2
    import -window root "pictures/$name-moved.png"
    echo "$name moved: $(convert "pictures/$name-moved.png" -format %k info:) colours"
    kill $letter; wait $letter 2>/dev/null
}
look plain LETTER_LOG=debug
look gl LETTER_LOG=debug VK_ICD_FILENAMES=/nonexistent VK_DRIVER_FILES=/nonexistent
openbox & sleep 2
look openbox LETTER_LOG=debug
picom -b --backend xrender; sleep 2
look picom LETTER_LOG=debug

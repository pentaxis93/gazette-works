# Shared lifecycle for prepared-day captures. Call prepare_begin before
# constructing the day's repositories, then prepare_capture after seed.json is
# ready.
prepare_begin() {
    if [ "$#" -ne 1 ]; then
        printf 'usage: %s <output>\n' "$0" >&2
        exit 2
    fi
    case $1 in
        /*) output=$1 ;;
        *) output=$PWD/$1 ;;
    esac
    if [ -f "$output" ] || [ -d "$output" ] || [ -L "$output" ]; then
        printf 'capture output already exists: %s\n' "$output" >&2
        exit 2
    fi
    work=$output.prepare.$$
    umask 077
    mkdir "$work"
    server=
    cleanup() {
        if [ -n "$server" ]; then
            kill -TERM "$server" 2>/dev/null || :
            wait "$server" 2>/dev/null || :
        fi
        rm -rf "$work"
    }
    trap cleanup 0
    trap 'exit 130' INT
    trap 'exit 143' TERM
    trap 'exit 129' HUP

    # Fixed identities and Git configuration keep the source objects repeatable.
    export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
    export GIT_AUTHOR_NAME='Example Maintainer' GIT_AUTHOR_EMAIL='maintainer@example.invalid'
    export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
    cp -R "$fixtures/site" "$work/site"
}

prepare_capture() {
    : > "$work/server.log"
    : > "$work/server.err"
    gazette-fakes serve --root "$work" > "$work/server.log" 2> "$work/server.err" &
    server=$!
    seed=
    site=
    attempt=0
    while [ -z "$seed" ] || [ -z "$site" ]; do
        while IFS='=' read -r name url; do
            case $name in
                seed) seed=$url ;;
                site) site=$url ;;
            esac
        done < "$work/server.log"
        if [ -n "$seed" ] && [ -n "$site" ]; then
            break
        fi
        if ! kill -0 "$server" 2>/dev/null || [ "$attempt" -ge 30 ]; then
            cat "$work/server.err" >&2
            printf 'prepared source servers did not start\n' >&2
            exit 1
        fi
        attempt=$((attempt + 1))
        sleep 1
    done

    gazette capture --seed-url "$seed" \
        --node-id z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2 \
        --site-url "$site" --output "$output"
}

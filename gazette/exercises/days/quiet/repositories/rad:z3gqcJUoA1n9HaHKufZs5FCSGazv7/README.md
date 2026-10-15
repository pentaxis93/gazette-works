# Waymark

Waymark is a hypothetical command-line reader for local walking-route files.
This repository, its software and its examples are invented for a reporting
exercise.

To display a route whose filename contains spaces, quote the path:

```sh
waymark show "routes/river walk.route"
```

The command reads the route from disk and lists the waypoints in file order.

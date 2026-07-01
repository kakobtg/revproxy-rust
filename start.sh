#!/bin/sh

# Start the control plane in the background
./control_plane &

# Wait a moment for the control plane to start up
sleep 2

# Start the reverse proxy in the foreground
./revproxy

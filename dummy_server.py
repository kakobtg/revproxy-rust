import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

class SimpleHTTPRequestHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        port = self.server.server_port
        if self.path == '/health':
            self.send_response(200)
            self.end_headers()
            self.wfile.write(f"OK from server on port {port}".encode('utf-8'))
        else:
            self.send_response(200)
            self.send_header('Content-type', 'text/plain')
            self.end_headers()
            message = f"Hello from backend server on port {port}!"
            self.wfile.write(message.encode('utf-8'))

    def log_message(self, format, *args):
        # Suppress default logging for cleaner output
        return

def run(server_class=HTTPServer, handler_class=SimpleHTTPRequestHandler, port=8081):
    if len(sys.argv) > 1:
        try:
            port = int(sys.argv[1])
        except (ValueError, IndexError):
            print(f"Invalid port '{sys.argv[1]}'. Usage: python3 dummy_server.py [port]")
            sys.exit(1)
    
    server_address = ('127.0.0.1', port)
    httpd = server_class(server_address, handler_class)
    print(f"Starting dummy server on http://127.0.0.1:{port}...")
    httpd.serve_forever()

if __name__ == "__main__":
    run()
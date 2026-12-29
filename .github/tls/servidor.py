"""Um HTTPS em localhost:8443, com o certificado de uma autoridade que ninguém conhece.

Faz o papel do proxy da empresa que reassina o tráfego. O teste
`confia_na_autoridade_instalada_no_sistema` (nucleo/src/rede.rs) fala com ele.
"""
import http.server
import ssl
import sys


class Resposta(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Length", "2")
        self.end_headers()
        self.wfile.write(b"ok")


pasta = sys.argv[1]
contexto = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
contexto.load_cert_chain(f"{pasta}/servidor.crt", f"{pasta}/servidor.key")
servidor = http.server.ThreadingHTTPServer(("127.0.0.1", 8443), Resposta)
servidor.socket = contexto.wrap_socket(servidor.socket, server_side=True)
servidor.serve_forever()

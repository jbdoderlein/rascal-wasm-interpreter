module ContentRuntimeFixture

extend Content;
import util::Webserver;

int captured = 1;
Response capturedReply(Request request) = plain("<captured>:<request.path>");
void setCaptured(int newValue) { captured = newValue; }
Body bodyValue(value payload) = value (type[value] expected) { return payload; };
Response echoBody(Request request) = response(request.content(#value));
bool nativeSignatures() {
  void(loc, Response(Request)) startServer = serve;
  void(loc) stopServer = shutdown;
  return true;
}

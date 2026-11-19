module deps::Shared
import Type;
data Message;
Message echo(Message m) = m;
type[Message] sharedType() = #Message;

module analysis::graphs::Graph
import IO;
alias Graph[&T]=rel[&T,&T];
@javaClass{org.rascalmpl.library.Prelude}
public java list[&T] shortestPathPair(Graph[&T] edges,&T From,&T To);
int version=initialize();
int initialize(){println("init");return 3;}
list[int] marked(rel[int,int] edges,int From,int To)=shortestPathPair(edges,From,To)+[version];

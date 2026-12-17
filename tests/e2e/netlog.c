// Test-only: logs every network connect() and name lookup a process (and its children) makes.
// Used by scripts/e2e_linux.py to prove TekBrowser makes no network requests on its own.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <netdb.h>
#include <arpa/inet.h>
#include <sys/socket.h>
#include <netinet/in.h>

static void logline(const char *kind, const char *what) {
    const char *path = getenv("NETLOG_FILE");
    if (!path) return;
    FILE *f = fopen(path, "a");
    if (!f) return;
    fprintf(f, "%d %s %s\n", getpid(), kind, what);
    fclose(f);
}

int connect(int fd, const struct sockaddr *addr, socklen_t len) {
    static int (*real)(int, const struct sockaddr *, socklen_t);
    if (!real) real = dlsym(RTLD_NEXT, "connect");
    char buf[128] = {0};
    if (addr && addr->sa_family == AF_INET) {
        const struct sockaddr_in *a = (const void *)addr;
        char ip[64]; inet_ntop(AF_INET, &a->sin_addr, ip, sizeof ip);
        snprintf(buf, sizeof buf, "%s:%d", ip, ntohs(a->sin_port));
        logline("CONNECT4", buf);
    } else if (addr && addr->sa_family == AF_INET6) {
        const struct sockaddr_in6 *a = (const void *)addr;
        char ip[64]; inet_ntop(AF_INET6, &a->sin6_addr, ip, sizeof ip);
        snprintf(buf, sizeof buf, "[%s]:%d", ip, ntohs(a->sin6_port));
        logline("CONNECT6", buf);
    }
    return real(fd, addr, len);
}

int getaddrinfo(const char *node, const char *service, const struct addrinfo *hints, struct addrinfo **res) {
    static int (*real)(const char *, const char *, const struct addrinfo *, struct addrinfo **);
    if (!real) real = dlsym(RTLD_NEXT, "getaddrinfo");
    logline("LOOKUP", node ? node : "(null)");
    return real(node, service, hints, res);
}

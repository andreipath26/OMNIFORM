#include <cstdio>
#include <cstring>
#include <fstream>

int main(int argc, char **argv)
{
    if (argc == 2 && std::strcmp(argv[1], "--version") == 0) {
        std::puts("OMNIFORM desktop-smoke 0.1.0");
        return 0;
    }
    if (argc >= 3 && std::strcmp(argv[1], "inspect") == 0) {
        // Fixture for the desktop QProcess contract: every path is received as
        // its own argv entry, including paths containing spaces.
        for (int i = 2; i < argc; ++i) {
            if (argv[i][0] == '\0') return 3;
            std::printf("path: %s\nkind: fixture\nreadable: true\n\n", argv[i]);
        }
        return 0;
    }
    if (argc >= 5 && std::strcmp(argv[1], "metadata") == 0
        && std::strcmp(argv[2], "set") == 0) {
        std::ifstream input(argv[3], std::ios::binary);
        std::ofstream output(argv[4], std::ios::binary | std::ios::trunc);
        if (!input || !output) return 4;
        output << input.rdbuf();
        if (!output) return 5;
        std::printf("metadata saved: %s\n", argv[4]);
        return 0;
    }
    return 2;
}

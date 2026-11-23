// Isolated test runtime. Never installed or connected to the system's MTS-ESP.
#include <cmath>
static double tuning[128];
static double channels[16][128];
static bool online = false;
static int clients = 0;
struct Init { Init() {
    for (int n=0; n<128; ++n) {
        tuning[n] = 440. * std::pow(2., (n-69.)/12.);
        for (int c=0; c<16; ++c) channels[c][n] = tuning[n];
    }
}};
static Init init;
extern "C" {
void MTS_RegisterClient() { ++clients; }
void MTS_DeregisterClient() { --clients; }
bool MTS_HasMaster() { return online; }
int MTS_GetVersionNumber() { return 0x00010003; }
const double* MTS_GetTuningTable() { return tuning; }
const double* MTS_GetMultiChannelTuningTable(signed char c) { return channels[c & 15]; }
bool MTS_UseMultiChannelTuning(signed char c) { return c == 3; }
bool MTS_ShouldFilterNote(char n, signed char) { return n == 61; }
bool MTS_ShouldFilterNoteMultiChannel(char n, signed char) { return n == 62; }
const char* MTS_GetScaleName() { return "GENDY isolated test scale"; }
void gendy_mts_test_master(bool enabled) { online = enabled; }
void gendy_mts_test_frequency(int note, int channel, double hz) {
    if (channel < 0) tuning[note] = hz; else channels[channel][note] = hz;
}
int gendy_mts_test_clients() { return clients; }
}

package linktitle

import (
	"context"
	"errors"
	"net"
	"net/http"
	"net/http/httptest"
	"net/netip"
	"strings"
	"syscall"
	"testing"
)

func allowAll(string, string, syscall.RawConn) error { return nil }

func TestParseTitle(t *testing.T) {
	cases := map[string]string{
		`<html><head><title> A  page &amp; more </title></head>`:                           "A page & more",
		`<head><title>Site | Post</title><meta property="og:title" content="Post"></head>`: "Post",
		`<head></head><body><title>late</title></body>`:                                    "",
		`plain text`: "",
	}
	for in, want := range cases {
		if got := parseTitle(strings.NewReader(in)); got != want {
			t.Errorf("parseTitle(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestFetchReadsHTMLTitles(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/old":
			http.Redirect(w, r, "/page", http.StatusFound)
		case "/page":
			w.Header().Set("Content-Type", "text/html; charset=utf-8")
			w.Write([]byte("<title>Hello</title>"))
		case "/data":
			w.Header().Set("Content-Type", "application/json")
			w.Write([]byte(`{"title":"no"}`))
		}
	}))
	defer srv.Close()
	c := client(allowAll)
	if got, err := fetch(context.Background(), c, srv.URL+"/old"); err != nil || got != "Hello" {
		t.Fatalf("redirected fetch = %q, %v", got, err)
	}
	if got, _ := fetch(context.Background(), c, srv.URL+"/data"); got != "" {
		t.Fatalf("non-HTML title = %q", got)
	}
	if _, err := fetch(context.Background(), c, "file:///etc/passwd"); err == nil {
		t.Fatal("file URL accepted")
	}
}

func TestFetchRefusesPrivateAddresses(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Write([]byte("<title>secret</title>"))
	}))
	defer srv.Close()
	if _, err := Fetch(context.Background(), srv.URL); !errors.Is(err, errBlocked) {
		t.Fatalf("loopback fetch err = %v", err)
	}
}

func TestRedirectsAreCheckedAfterResolution(t *testing.T) {
	inner := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Write([]byte("<title>secret</title>"))
	}))
	defer inner.Close()
	outer := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, inner.URL, http.StatusFound)
	}))
	defer outer.Close()
	_, outerPort, _ := net.SplitHostPort(outer.Listener.Addr().String())
	onlyOuter := func(_, address string, _ syscall.RawConn) error {
		if _, port, _ := net.SplitHostPort(address); port != outerPort {
			return errBlocked
		}
		return nil
	}
	if _, err := fetch(context.Background(), client(onlyOuter), outer.URL); !errors.Is(err, errBlocked) {
		t.Fatalf("redirect to a blocked address err = %v", err)
	}
}

func TestIsPublic(t *testing.T) {
	for addr, want := range map[string]bool{
		"93.184.216.34": true, "2606:4700::1111": true,
		"127.0.0.1": false, "10.1.2.3": false, "192.168.1.201": false, "172.16.0.1": false,
		"169.254.169.254": false, "100.100.1.1": false, "0.0.0.0": false, "::1": false,
		"fe80::1": false, "fd00::1": false, "::ffff:127.0.0.1": false, "64:ff9b::a00:1": false,
	} {
		if got := isPublic(netip.MustParseAddr(addr)); got != want {
			t.Errorf("isPublic(%s) = %v", addr, got)
		}
	}
}
